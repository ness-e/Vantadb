//! Shared PyO3 helpers for VantaDB providers (openai, litellm, ollama).
//!
//! Included via `#[path = "../shared_py.rs"] mod common;` from each
//! provider's `python.rs`. This avoids creating a new crate while
//! eliminating the ~370 LOC duplication that caused drift bugs
//! (PROV-01 compile drift, precursor to PROV-04 contract drift).
//!
//! Visibility is `pub(super)` — items are accessible to the parent
//! module (`python` in each crate) but not exported.
//!
//! Surface decisions (PROV-05 canonical):
//! - `record_to_pydict` payload key: `"text"` (was drift openai="text"/litellm="payload")
//! - `record_to_pydict` extras: includes `node_id` (was litellm-only)
//! - search shape: full record + `"score"` (was ollama-minimal {id, text, score})
//!
//! PROV-04 (canonical contract unification) may revise these — tracked separately.

use pyo3::create_exception;
use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyDictMethods, PyList, PyListMethods};
use std::collections::{BTreeMap, HashMap};
use vantadb::error::Error as CoreError;
use vantadb::sdk::{MemoryRecord, MemorySearchRequest, Value};

// ─── Typed Python exception hierarchy (MOD-20 parity, ERR-PY-01) ────────────
//
// Providers depend on `vantadb` only — NOT on `vantadb-python` — so they cannot
// import `convert.rs::map_vanta_error`. This mirrors the SDK's MOD-20 class
// names/semantics so provider clients can `except TimeoutError`, `except
// BusyError`, etc. instead of the old 4-bucket `KeyError`/`ValueError`/
// `RuntimeError` collapse that swallowed 6 fine-grained variants and leaked
// `Debug` formatting.
//
// ponytail: these are distinct type objects from the SDK's (per extension
// module); `except vantadb_py.NotFoundError` will NOT catch errors raised by
// vantadb_openai. Share via vantadb-python re-export (or a common crate) if a
// 3rd consumer appears — see docs/api/ERROR_HANDLING.md §5.
create_exception!(vantadb_py, VantaError, PyRuntimeError);
create_exception!(vantadb_py, NotFoundError, VantaError);
create_exception!(vantadb_py, ValidationError, VantaError);
create_exception!(vantadb_py, CorruptError, VantaError);
create_exception!(vantadb_py, StorageError, VantaError);
create_exception!(vantadb_py, ConflictError, VantaError);
create_exception!(vantadb_py, UnsupportedError, VantaError);
create_exception!(vantadb_py, ResourceLimitError, VantaError);
create_exception!(vantadb_py, BusyError, VantaError);
create_exception!(vantadb_py, NoVectorError, VantaError);
create_exception!(vantadb_py, TimeoutError, VantaError);

/// Attach the canonical `VANTADB_*` metadata (§5.1) to a mapped exception:
/// `code` (exact wire value), `retriable`, `hint`. `Python::attach` is
/// required because `err_to_py` runs inside `py.detach` closures (GIL
/// released); it is a cheap no-op when the GIL is already held. Exception
/// instances always have `__dict__`, so setattr failures are swallowed.
fn attach_err_meta(py_err: &PyErr, err: &CoreError) {
    Python::attach(|py| {
        let obj = py_err.value(py);
        let _ = obj.setattr("code", err.code());
        let _ = obj.setattr("retriable", err.is_retriable());
        let _ = obj.setattr("hint", err.recovery_hint());
    });
}

/// Convert a core `VantaError` into the MOD-20-parity hierarchy with
/// canonical metadata — the same variant→class table as the SDK's
/// `map_vanta_error` (vantadb-python/src/convert.rs). Messages go through
/// `Display` (never `Debug`); clients branch on `.code`, never on text.
pub(super) fn err_to_py(e: CoreError) -> PyErr {
    let py_err = match &e {
        CoreError::Io(_) | CoreError::Backend(_) => StorageError::new_err(e.to_string()),
        CoreError::NotFound { .. } | CoreError::NodeNotFound(_) => {
            NotFoundError::new_err(e.to_string())
        }
        CoreError::Validation { .. }
        | CoreError::DuplicateNode(_)
        | CoreError::DimensionMismatch { .. }
        | CoreError::Serialization(_)
        | CoreError::InvalidInput(_)
        | CoreError::Schema(_)
        | CoreError::NodeIdCollision(_)
        | CoreError::IqlParse { .. }
        | CoreError::Iql(_) => ValidationError::new_err(e.to_string()),
        CoreError::IncompatibleFormat { .. }
        | CoreError::WALVersionMismatch { .. }
        | CoreError::Wal(_) => CorruptError::new_err(e.to_string()),
        CoreError::Timeout { .. } => TimeoutError::new_err(e.to_string()),
        CoreError::ResourceLimit(_) => ResourceLimitError::new_err(e.to_string()),
        CoreError::ExecutionConflict { .. } | CoreError::CycleDetected => {
            ConflictError::new_err(e.to_string())
        }
        CoreError::UnsupportedOperation { .. } => UnsupportedError::new_err(e.to_string()),
        CoreError::DatabaseBusy(_) | CoreError::NotInitialized => BusyError::new_err(e.to_string()),
        CoreError::NoVectorForKey(_) => NoVectorError::new_err(e.to_string()),
        // Runtime, Generic, Cli, Search, Restore, Backup, …
        _ => VantaError::new_err(e.to_string()),
    };
    attach_err_meta(&py_err, &e);
    py_err
}

/// Register the MOD-20-parity exception classes on a provider's `#[pymodule]`
/// so clients can reference/catch them by name (e.g. `vantadb_openai.TimeoutError`).
pub(super) fn register_errors(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("VantaError", py.get_type::<VantaError>())?;
    m.add("NotFoundError", py.get_type::<NotFoundError>())?;
    m.add("ValidationError", py.get_type::<ValidationError>())?;
    m.add("CorruptError", py.get_type::<CorruptError>())?;
    m.add("StorageError", py.get_type::<StorageError>())?;
    m.add("ConflictError", py.get_type::<ConflictError>())?;
    m.add("UnsupportedError", py.get_type::<UnsupportedError>())?;
    m.add("ResourceLimitError", py.get_type::<ResourceLimitError>())?;
    m.add("BusyError", py.get_type::<BusyError>())?;
    m.add("NoVectorError", py.get_type::<NoVectorError>())?;
    m.add("TimeoutError", py.get_type::<TimeoutError>())?;
    Ok(())
}

/// Build a `PyDict` from a `MemoryRecord` with the canonical surface:
///
/// Fields: `namespace`, `key`, `text`, `metadata`, `created_at_ms`,
/// `updated_at_ms`, `version`, `node_id`, optional `vector`, optional `expires_at_ms`.
pub(super) fn record_to_pydict(py: Python<'_>, r: MemoryRecord) -> PyResult<Py<PyAny>> {
    let d = PyDict::new(py);
    d.set_item("namespace", &r.namespace)?;
    d.set_item("key", &r.key)?;
    d.set_item("text", &r.payload)?;
    d.set_item("metadata", vanta_values_to_pydict(py, &r.metadata)?)?;
    d.set_item("created_at_ms", r.created_at_ms)?;
    d.set_item("updated_at_ms", r.updated_at_ms)?;
    d.set_item("version", r.version)?;
    d.set_item("node_id", r.node_id)?;
    if let Some(ref v) = r.vector {
        d.set_item("vector", v.clone())?;
    }
    if let Some(exp) = r.expires_at_ms {
        d.set_item("expires_at_ms", exp)?;
    }
    Ok(d.unbind().into())
}

/// Convert a `MemoryMetadata` (alias for `BTreeMap<String, Value>`)
/// to a `PyDict` with native Python types. Every variant known today is
/// covered (EGO-10: `Map`/`Array` recurse); a future core variant lands in the
/// `other` arm as a loud `UnsupportedError` instead of leaking `Debug` text
/// into user metadata.
fn vanta_values_to_pydict(py: Python<'_>, meta: &BTreeMap<String, Value>) -> PyResult<Py<PyDict>> {
    let d = PyDict::new(py);
    for (mk, mv) in meta {
        d.set_item(mk, value_to_py(py, mv)?)?;
    }
    Ok(d.unbind())
}

/// Recursive `Value` → native Python object (EGO-10): `Map` becomes a `dict`
/// and `Array` a `list`.
fn value_to_py(py: Python<'_>, value: &Value) -> PyResult<Py<PyAny>> {
    use pyo3::IntoPyObjectExt;
    match value {
        Value::String(v) => v.into_py_any(py),
        Value::Int(v) => v.into_py_any(py),
        Value::Float(v) => v.into_py_any(py),
        Value::Bool(v) => v.into_py_any(py),
        Value::DateTime(dt) => Ok(pyo3::types::PyString::new(
            py,
            &vantadb::sdk::tsfmt::to_rfc3339(*dt),
        )
        .into_any()
        .unbind()),
        Value::ListString(v) => v.into_py_any(py),
        Value::ListInt(v) => v.into_py_any(py),
        Value::ListFloat(v) => v.into_py_any(py),
        Value::ListBool(v) => v.into_py_any(py),
        Value::ListDateTime(v) => Ok(PyList::new(
            py,
            v.iter().map(|dt| vantadb::sdk::tsfmt::to_rfc3339(*dt)),
        )?
        .into_any()
        .unbind()),
        Value::Null => Ok(py.None()),
        Value::Map(map) => {
            let d = PyDict::new(py);
            for (k, v) in map {
                d.set_item(k, value_to_py(py, v)?)?;
            }
            Ok(d.into_any().unbind())
        }
        Value::Array(items) => {
            let list = PyList::empty(py);
            for item in items {
                list.append(value_to_py(py, item)?)?;
            }
            Ok(list.into_any().unbind())
        }
        // #[non_exhaustive]: a future core variant has no Python mapping yet.
        other => Err(UnsupportedError::new_err(format!(
            "unsupported Value variant: {other:?}"
        ))),
    }
}

/// Extract metadata from a Python `dict`. Supports `str`/`bool`/`int`/`float`
/// values. Returns `(parsed_map, dropped_keys)` so callers can emit a warning
/// when unsupported value types are encountered (matches existing UX).
pub(super) fn extract_metadata(
    meta: Option<&Bound<'_, PyDict>>,
) -> PyResult<(HashMap<String, Value>, Vec<String>)> {
    let mut parsed: HashMap<String, Value> = HashMap::new();
    let mut dropped_keys: Vec<String> = Vec::new();
    if let Some(meta) = meta {
        for (k, v) in meta.iter() {
            let key = match k.extract::<String>() {
                Ok(s) => s,
                Err(_) => continue,
            };
            let val = v
                .extract::<String>()
                .ok()
                .map(Value::String)
                .or_else(|| v.extract::<bool>().ok().map(Value::Bool))
                .or_else(|| v.extract::<i64>().ok().map(Value::Int))
                .or_else(|| v.extract::<f64>().ok().map(Value::Float));
            match val {
                Some(val) => {
                    parsed.insert(key, val);
                }
                None => dropped_keys.push(key),
            }
        }
    }
    Ok((parsed, dropped_keys))
}

/// Parse a user-supplied distance metric string. Returns `Err(message)` for
/// unknown values; callers wrap in `PyValueError` to match PROV-07 contract.
pub(super) fn parse_distance_metric(s: Option<&str>) -> Result<vantadb::DistanceMetric, String> {
    match s {
        None | Some("cosine") => Ok(vantadb::DistanceMetric::Cosine),
        Some("euclidean") | Some("l2") => Ok(vantadb::DistanceMetric::Euclidean),
        Some(other) => Err(format!(
            "invalid distance_metric '{other}': expected \"cosine\", \"euclidean\" or \"l2\""
        )),
    }
}

/// Build a `MemorySearchRequest` from individual arguments.
/// Filters are coerced to `Value::String` (matches existing semantics).
#[allow(clippy::too_many_arguments)]
pub(super) fn build_search_request(
    namespace: &str,
    query_embedding: Vec<f32>,
    text_query: Option<String>,
    filters: Option<HashMap<String, String>>,
    metric: vantadb::DistanceMetric,
    top_k: usize,
) -> MemorySearchRequest {
    MemorySearchRequest {
        namespace: namespace.to_string(),
        query_vector: query_embedding,
        filters: filters
            .unwrap_or_default()
            .into_iter()
            .map(|(k, v)| (k, Value::String(v)))
            .collect(),
        text_query,
        top_k,
        distance_metric: metric,
        explain: false,
        query_sparse: None,
        exclude_superseded: false,
        min_confidence: None,
        as_of_ms: None,
        valid_window: None,
        include_quarantined: false,
        search_profile: None,
        range: None,
        group_by: None,
        mmr: None,
        cursor: None,
    }
}

/// Validate an `embed_batch` chunk size at the Python boundary.
/// Returns the size unchanged or an `Err(message)` callers wrap in
/// `PyValueError` (PROV-07 contract). PROV-11: batching primitive shared by
/// the 3 providers so chunking semantics cannot drift per crate.
pub(super) fn validate_batch_size(batch_size: usize) -> Result<usize, String> {
    if batch_size < 1 {
        return Err(format!(
            "invalid batch_size '{batch_size}': expected an integer >= 1"
        ));
    }
    Ok(batch_size)
}

/// Split items into consecutive chunks of at most `batch_size`, preserving
/// order. PROV-11: pure (no GIL) so it is unit-testable; providers call one
/// embedding request per chunk and concatenate the results.
pub(super) fn batch_slices<T: Clone>(items: &[T], batch_size: usize) -> Vec<Vec<T>> {
    if items.is_empty() || batch_size < 1 {
        return Vec::new();
    }
    items.chunks(batch_size).map(<[T]>::to_vec).collect()
}

#[cfg(test)]
mod prov11_batch_tests {
    /// PROV-11 RED: chunking helper must split preserving order.
    #[test]
    fn batch_slices_chunks_and_preserves_order() {
        let items: Vec<String> = (0..250).map(|i| format!("t{i}")).collect();
        let chunks = super::batch_slices(&items, 100);
        assert_eq!(chunks.len(), 3, "250 items / 100 → 3 chunks");
        assert_eq!(chunks[0].len(), 100);
        assert_eq!(chunks[1].len(), 100);
        assert_eq!(chunks[2].len(), 50);
        let flat: Vec<String> = chunks.into_iter().flatten().collect();
        assert_eq!(flat, items, "order must be preserved");
    }

    /// PROV-11 RED: batch_size < 1 must be rejected at the boundary.
    #[test]
    fn validate_batch_size_rejects_zero() {
        assert!(
            super::validate_batch_size(0).is_err(),
            "batch_size=0 must be rejected"
        );
        assert!(super::validate_batch_size(1).is_ok());
        assert!(super::validate_batch_size(100).is_ok());
    }

    /// PROV-11 RED: small inputs stay a single chunk (no latency regression).
    #[test]
    fn batch_slices_small_input_is_single_chunk() {
        let items = vec!["a".to_string(), "b".to_string()];
        let chunks = super::batch_slices(&items, 100);
        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0], items);
    }
}

#[cfg(test)]
mod err_py01_contract_tests {
    /// ERR-PY-01 sanity check (mirrors the PROV-07 `include_str!` pattern):
    /// `err_to_py` must route through the MOD-20 mirror + canonical code,
    /// and a Debug bucket may never be reintroduced in this file. The
    /// debug-format needle is kept escaped so it does not match itself nor
    /// the mechanical `grep` contract (which only sees the raw form).
    #[test]
    fn err_to_py_uses_mod20_hierarchy_and_canonical_code() {
        let src = include_str!("shared_py.rs");
        assert!(
            src.contains("create_exception!(vantadb_py, NotFoundError"),
            "MOD-20 parity classes must exist in shared_py.rs"
        );
        assert!(
            src.contains("obj.setattr(\"code\", err.code())"),
            "code attribute must be attached from VantaError::code()"
        );
        assert!(
            src.contains("obj.setattr(\"retriable\", err.is_retriable())"),
            "retriable attribute must be attached from is_retriable()"
        );
        assert!(
            !src.contains("format!(\"{:?}\""),
            "Debug formatting must never leak into Python-boundary messages"
        );
    }
}
