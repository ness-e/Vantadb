//! Input validation helpers for MCP tool parameters.

use crate::config::McpConfig;
use crate::error::McpError;
use serde::Serialize;
use serde_json::{json, Value};
use tracing::error;

// ── Input validation helpers ───────────────────────────────────────────────

pub(crate) fn validate_identifier(
    value: &str,
    label: &str,
    max_len: usize,
) -> Result<(), McpError> {
    if value.is_empty() {
        return Err(McpError::validation(format!(
            "'{}' must not be empty",
            label
        )));
    }
    if value.len() > max_len {
        return Err(McpError::validation(format!(
            "'{}' exceeds maximum length of {} bytes",
            label, max_len
        )));
    }
    if value.contains('\0') {
        return Err(McpError::validation(format!(
            "'{}' contains null byte",
            label
        )));
    }
    Ok(())
}

/// MCP-34: stricter validator for identifier-shaped values that become a
/// single filesystem path segment (snapshot names, label keys, etc.).
/// Rejects path separators, '.', and '..' so the value can only be a
/// single, clean directory name. Defense in depth: the core
/// (`StorageEngine::validate_snapshot_name`) also rejects these, but the
/// MCP layer must reject first so an attacker probing the surface never
/// gets the core's filesystem error path.
///
/// Use this INSTEAD of `validate_identifier` only for fields used as a
/// single path segment — namespaces can legitimately contain `/` (e.g.
/// `mmd/s1/history` → IQL table `mmd_s1_history`), so they should keep
/// using the permissive `validate_identifier`. File paths (e.g.
/// `bulk_import_file.path`) use [`validate_safe_path`], which allows `/`
/// in relative paths but blocks `..`, absolute paths, and null bytes.
pub(crate) fn validate_path_segment(
    value: &str,
    label: &str,
    max_len: usize,
) -> Result<(), McpError> {
    validate_identifier(value, label, max_len)?;
    let mut components = std::path::Path::new(value).components();
    let single_normal = matches!(components.next(), Some(std::path::Component::Normal(_)))
        && components.next().is_none();
    if value.contains('/')
        || value.contains('\\')
        || value == "."
        || value == ".."
        || !single_normal
        || (cfg!(windows) && (value.contains(':') || value.ends_with(['.', ' '])))
    {
        return Err(McpError::validation(format!(
            "'{label}' must be a plain identifier (no path separators, '.', or '..')"
        )));
    }
    Ok(())
}

/// MCP-34 + FIND-1043: validator for filesystem paths the MCP layer passes
/// through to the host filesystem (e.g. `bulk_import_file.path`). Allows `/`
/// as a separator in RELATIVE paths, but blocks `..` (parent-directory
/// traversal), null bytes, Windows-style `\` separators (so cross-platform
/// clients can't sneak in a Windows-only escape on a Unix host), and
/// ABSOLUTE paths (POSIX `/...`, Windows drive `C:...`/`C:/...`, UNC
/// `//server/...`) — the MCP `path` parameter is model/tool-generated
/// input, i.e. untrusted, so it may only name files relative to the server
/// working directory. The file-IO layer enforces existence and the size
/// cap — this guard only shapes the surface.
pub(crate) fn validate_safe_path(value: &str, label: &str, max_len: usize) -> Result<(), McpError> {
    validate_identifier(value, label, max_len)?;
    // FIND-1043: absolute forms — POSIX root, Windows drive (absolute or
    // drive-relative), and UNC shares (also caught by the leading-`/` rule).
    let bytes = value.as_bytes();
    let is_absolute = value.starts_with('/')
        || (bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':');
    if is_absolute
        || value.contains('\0')
        || value.contains('\\')
        || value.split(['/', '\\']).any(|seg| seg == "..")
    {
        return Err(McpError::validation(format!(
            "'{label}' must be a safe filesystem path (no '..', '\\', null bytes, or absolute paths)"
        )));
    }
    Ok(())
}

pub(crate) fn validate_payload(value: &str, max_len: usize) -> Result<(), McpError> {
    if value.len() > max_len {
        return Err(McpError::validation(format!(
            "Payload exceeds maximum length of {} bytes",
            max_len
        )));
    }
    Ok(())
}

pub(crate) fn validate_vector(array: &[Value], max_dim: usize) -> Result<Vec<f32>, McpError> {
    if array.is_empty() {
        return Err(McpError::validation("Vector must not be empty"));
    }
    if array.len() > max_dim {
        return Err(McpError::validation(format!(
            "Vector dimension {} exceeds maximum {}",
            array.len(),
            max_dim
        )));
    }
    let mut v = Vec::with_capacity(array.len());
    for val in array {
        let f = val
            .as_f64()
            .ok_or_else(|| McpError::validation("Vector elements must be numbers"))?;
        if !f.is_finite() {
            return Err(McpError::validation(
                "Vector elements must be finite numbers",
            ));
        }
        v.push(f as f32);
    }
    Ok(v)
}

/// Validate an MCP `search_profile` object against the config bounds.
///
/// The wire format is the serde shape of `SearchProfileConfig` itself
/// (mode + optional rrf_k/candidate_k), so parsing delegates to the core's
/// `Deserialize` — single source of truth (MEM-01) and guaranteed shape
/// parity with the native API and the IQL `PROFILE` clause (D13/D19).
/// Explicit numeric bounds are enforced here: `candidate_k` is a per-channel
/// candidate budget that could inflate memory (same trust-boundary pattern as
/// MCP-04's dimension check); `rrf_k = 0` would produce a degenerate fusion.
pub(crate) fn validate_search_profile(
    obj: &serde_json::Map<String, Value>,
    config: &McpConfig,
) -> Result<vantadb::sdk::SearchProfileConfig, McpError> {
    let profile: vantadb::sdk::SearchProfileConfig =
        serde_json::from_value(Value::Object(obj.clone()))
            .map_err(|e| McpError::validation(format!("search_profile: {}", e)))?;
    if let Some(k) = profile.rrf_k {
        if k < 1 || k > config.max_rrf_k {
            return Err(McpError::validation(format!(
                "search_profile.rrf_k must be in 1..={} (got {})",
                config.max_rrf_k, k
            )));
        }
    }
    if let Some(k) = profile.candidate_k {
        if k < 1 || k > config.max_candidate_k {
            return Err(McpError::validation(format!(
                "search_profile.candidate_k must be in 1..={} (got {})",
                config.max_candidate_k, k
            )));
        }
    }
    Ok(profile)
}

/// Convert a single JSON metadata value into a `Value`.
///
/// Scalars map 1:1. `null` and homogeneous arrays are delegated to the core,
/// which represents them as `Value::Null` / `Value::List*` and
/// filters them by strict equality (`matches_memory_filters`). This mirrors
/// the Python binding's `py_any_to_value` contract (ERR-026: a filter must
/// never be silently dropped — either the core applies it or the MCP rejects
/// the request with an explicit error). JSON objects have no `Value`
/// variant and are rejected.
pub(crate) fn json_value_to_vanta_value(
    key: &str,
    val: &Value,
) -> Result<vantadb::sdk::Value, McpError> {
    if let Some(s) = val.as_str() {
        return Ok(vantadb::sdk::Value::String(s.to_string()));
    }
    if let Some(b) = val.as_bool() {
        return Ok(vantadb::sdk::Value::Bool(b));
    }
    if let Some(i) = val.as_i64() {
        return Ok(vantadb::sdk::Value::Int(i));
    }
    if let Some(f) = val.as_f64() {
        return Ok(vantadb::sdk::Value::Float(f));
    }
    if val.is_null() {
        return Ok(vantadb::sdk::Value::Null);
    }
    if let Some(items) = val.as_array() {
        return json_array_to_vanta_value(key, items);
    }
    Err(McpError::invalid_params(format!(
        "metadata field '{key}' has unsupported type object — supported: string, boolean, integer, float, null, or an array of one of those"
    )))
}

/// Convert a homogeneous JSON array into the matching `Value::List*`
/// variant, mirroring `py_any_to_value`: the first element fixes the element
/// type and every element must match. Empty arrays become an empty string
/// list. Mixed-type, nested, or null-containing arrays cannot be represented
/// by the core and are rejected explicitly.
pub(crate) fn json_array_to_vanta_value(
    key: &str,
    items: &[Value],
) -> Result<vantadb::sdk::Value, McpError> {
    let Some(first) = items.first() else {
        return Ok(vantadb::sdk::Value::ListString(Vec::new()));
    };

    if first.as_str().is_some() {
        let mut out = Vec::with_capacity(items.len());
        for item in items {
            match item.as_str() {
                Some(v) => out.push(v.to_string()),
                None => return Err(mixed_array_error(key)),
            }
        }
        return Ok(vantadb::sdk::Value::ListString(out));
    }
    if first.as_bool().is_some() {
        let mut out = Vec::with_capacity(items.len());
        for item in items {
            match item.as_bool() {
                Some(v) => out.push(v),
                None => return Err(mixed_array_error(key)),
            }
        }
        return Ok(vantadb::sdk::Value::ListBool(out));
    }
    // i64 before f64: integral arrays (e.g. [1, 2]) must stay ListInt, not
    // ListFloat, so equality against stored Int metadata keeps matching.
    if first.as_i64().is_some() {
        let mut out = Vec::with_capacity(items.len());
        for item in items {
            match item.as_i64() {
                Some(v) => out.push(v),
                None => return Err(mixed_array_error(key)),
            }
        }
        return Ok(vantadb::sdk::Value::ListInt(out));
    }
    if first.as_f64().is_some() {
        let mut out = Vec::with_capacity(items.len());
        for item in items {
            match item.as_f64() {
                Some(v) => out.push(v),
                None => return Err(mixed_array_error(key)),
            }
        }
        return Ok(vantadb::sdk::Value::ListFloat(out));
    }

    Err(mixed_array_error(key))
}

pub(crate) fn mixed_array_error(key: &str) -> McpError {
    McpError::invalid_params(format!(
        "metadata field '{key}' has unsupported array — elements must all be the same type: string, boolean, integer, or float (no nested arrays, objects, or null)"
    ))
}

/// Parse a JSON sparse vector object into the core `SparseVector`.
///
/// The sparse vector format is an OBJECT mapping dimension id → weight
/// (e.g. `{"0": 0.5, "7": 1.25}`), matching `SparseVector(BTreeMap<u32, f32>)`
/// in `src/node/vector_data.rs`. Keys must parse as unsigned integers; values
/// must be finite numbers. Unlike dense `vector`, an empty object is valid
/// (a sparse vector with no entries).
pub(crate) fn parse_sparse_vector(
    obj: &serde_json::Map<String, Value>,
) -> Result<vantadb::SparseVector, McpError> {
    let mut sparse = vantadb::SparseVector::new();
    for (dim, val) in obj {
        let dim: u32 = dim.parse().map_err(|_| {
            McpError::invalid_params(format!(
                "sparse_vector key '{dim}' is not a valid dimension id (expected unsigned integer)"
            ))
        })?;
        let weight = val.as_f64().ok_or_else(|| {
            McpError::invalid_params(format!(
                "sparse_vector dimension '{dim}' must have a numeric weight"
            ))
        })?;
        if !weight.is_finite() {
            return Err(McpError::invalid_params(format!(
                "sparse_vector dimension '{dim}' must have a finite weight"
            )));
        }
        sparse.insert(dim, weight as f32);
    }
    Ok(sparse)
}

pub(crate) fn parse_metadata(
    obj: &serde_json::Map<String, Value>,
) -> Result<vantadb::sdk::MemoryMetadata, McpError> {
    let mut meta = vantadb::sdk::MemoryMetadata::new();
    for (key, val) in obj {
        meta.insert(key.clone(), json_value_to_vanta_value(key, val)?);
    }
    Ok(meta)
}

/// Parse a JSON `filters` object into an operator-based `MemoryFilter`, plus
/// an optional `$or` group ([`FilterAny`](vantadb::sdk::FilterAny)), accepting
/// BOTH published filter formats (AUD-048 — unified semantics with the CLI
/// channel):
///
/// - Flat values `{"field": value}` → implicit equality (`$eq`). This is the
///   MCP's long-published form and keeps working unchanged.
/// - Operator objects `{"field": {"$eq": v}}` / `{"field": {"$gt": v}}` etc.
///   → explicit operators, matching the CLI's `parse_filter_json`.
/// - `$or` (FIND-180) → `{"$or": [{"kind": "note"}, {"kind": "task", "n": {"$gt": 2}}]}`:
///   OR of AND-clauses, each branch using the same flat/operator grammar. One
///   level only (a branch cannot nest `$or`), at least one non-empty branch, at
///   most [`MAX_FILTER_ANY_BRANCHES`](vantadb::sdk::MAX_FILTER_ANY_BRANCHES).
///
/// Any object value whose keys are not known operators is rejected explicitly
/// (never silently ignored), same error contract as the CLI channel.
pub(crate) fn parse_filter_ops(
    obj: &serde_json::Map<String, Value>,
) -> Result<(vantadb::sdk::MemoryFilter, Option<vantadb::sdk::FilterAny>), McpError> {
    use vantadb::sdk::{FilterAny, FilterOp, MemoryFilterItem, MAX_FILTER_ANY_BRANCHES};

    let mut ops = Vec::with_capacity(obj.len());
    let mut any_branches: Vec<vantadb::sdk::MemoryFilter> = Vec::new();
    let mut saw_or = false;
    for (field, spec) in obj {
        if field == "$or" {
            saw_or = true;
            let branches = spec.as_array().ok_or_else(|| {
                McpError::invalid_params("'$or' must be an array of filter objects")
            })?;
            if branches.len() > MAX_FILTER_ANY_BRANCHES {
                return Err(McpError::validation(format!(
                    "'$or' accepts at most {MAX_FILTER_ANY_BRANCHES} branches, got {}",
                    branches.len()
                )));
            }
            for branch in branches {
                let branch_obj = branch.as_object().ok_or_else(|| {
                    McpError::invalid_params("each '$or' branch must be a filter object")
                })?;
                let (branch_ops, nested) = parse_filter_ops(branch_obj)?;
                if nested.is_some() {
                    return Err(McpError::invalid_params(
                        "'$or' cannot be nested inside a '$or' branch",
                    ));
                }
                any_branches.push(branch_ops);
            }
            continue;
        }
        if field.starts_with('$') {
            return Err(McpError::invalid_params(format!(
                "Unknown filter operator '{field}'. Supported: $or (group), $eq, $neq, $gt, $gte, $lt, $lte"
            )));
        }

        let Some(spec_obj) = spec.as_object() else {
            // Flat value → implicit equality (MCP published flat form).
            ops.push(MemoryFilterItem {
                field: field.clone(),
                op: FilterOp::Eq,
                value: json_value_to_vanta_value(field, spec)?,
            });
            continue;
        };

        for (op_str, val_json) in spec_obj {
            let op = match op_str.as_str() {
                "$eq" => FilterOp::Eq,
                "$neq" => FilterOp::Neq,
                "$gt" => FilterOp::Gt,
                "$gte" => FilterOp::Gte,
                "$lt" => FilterOp::Lt,
                "$lte" => FilterOp::Lte,
                other => {
                    return Err(McpError::invalid_params(format!(
                        "Unknown filter operator '{other}' for field '{field}'. Supported: $eq, $neq, $gt, $gte, $lt, $lte"
                    )))
                }
            };
            let value = json_value_to_vanta_value(field, val_json)?;
            ops.push(MemoryFilterItem {
                field: field.clone(),
                op,
                value,
            });
        }
    }
    let any = if saw_or {
        let any = FilterAny::Any(any_branches);
        any.validate()
            .map_err(|e| McpError::validation(e.to_string()))?;
        Some(any)
    } else {
        None
    };
    Ok((ops, any))
}

/// Parse a graph node id from a JSON-RPC value.
///
/// Node ids are u128: JSON numbers lose precision above 2^53 and cannot
/// represent ids above 2^64, so MCP clients MUST pass ids as decimal strings.
/// A numeric value is still accepted for backward compatibility, mirroring
/// `vantadb::sdk::u128_serde`.
pub(crate) fn parse_node_id(val: &Value) -> Option<u128> {
    if let Some(s) = val.as_str() {
        return s.parse().ok();
    }
    val.as_u64().map(u128::from)
}

/// Serialize value to JSON string; on error produces a JSON-error string rather
/// than silently returning "".
pub(crate) fn escape_iql_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            c if c.is_control() => {
                out.push_str(&format!("\\x{:02x}", c as u8));
            }
            c => out.push(c),
        }
    }
    out
}

pub(crate) fn serialize_content(value: &impl Serialize) -> String {
    serde_json::to_string(value).unwrap_or_else(|e| {
        error!(%e, "serialize_content: serialization failed");
        r#"{"error":"Serialization failed"}"#.to_string()
    })
}

pub(crate) fn text_content(text: String) -> Value {
    json!({"content": [{"type": "text", "text": text}]})
}

/// MCP 2025-06-18 structured output: returns both `content` (text) and
/// `structuredContent` (machine-parsable JSON) per spec. The text payload
/// is the JSON serialization; structuredContent is the parsed Value itself.
pub(crate) fn structured_text_content(structured: &Value) -> Value {
    let text = serde_json::to_string(structured).unwrap_or_else(|e| {
        error!(%e, "structured_text_content: serialization failed");
        r#"{"error":"Serialization failed"}"#.to_string()
    });
    json!({"content": [{"type": "text", "text": text}], "structuredContent": structured.clone()})
}

/// Serialize `value` and return a structured response (text + structuredContent).
pub(crate) fn text_content_structured(value: &impl Serialize) -> Value {
    let structured = serde_json::to_value(value).unwrap_or_else(|e| {
        error!(%e, "text_content_structured: to_value failed");
        json!({"error": "Serialization failed"})
    });
    structured_text_content(&structured)
}

/// MCP-39: emit a search-style response that keeps the `content[0].text`
/// payload as the raw hits array (preserves back-compat for clients/tests
/// parsing `text` as `Vec<Value>`) while the new `byte_count` and
/// `truncated` metadata lives under `structuredContent` only. The
/// `budget_value` helper trims trailing hits if the array alone exceeds
/// `byte_budget`.
///
/// SCH-07: `abstention` carries `(abstained, reason_code)` for the
/// page-shaped search tools (`memory_search`, `search_with_method`) — the
/// stable signal lands in `structuredContent` (`abstained` +
/// `abstention_reason`) so an emptied page is never silent. Callers with no
/// abstention concept (`search_semantic`) pass `None` and keep the historic
/// envelope shape unchanged.
pub(crate) fn text_content_hits_with_budget<T: Serialize>(
    hits: &T,
    byte_budget: usize,
    abstention: Option<(bool, Option<&str>)>,
) -> Value {
    // Serialize the raw hits into the text payload (preserves the array
    // shape clients and tests expect).
    let text_hits = serde_json::to_value(hits).unwrap_or_else(|e| {
        error!(%e, "text_content_hits_with_budget: to_value failed");
        json!({"error": "Serialization failed"})
    });

    // Apply byte budget: if the hits array alone fits, no truncation. If not,
    // pop trailing entries (top-level array, since hits is a JSON array).
    let (budgeted_hits, truncated, byte_count) = budget_value(&text_hits, byte_budget);

    // text payload: the (possibly truncated) raw hits array.
    let text = serde_json::to_string(&budgeted_hits).unwrap_or_else(|e| {
        error!(%e, "text_content_hits_with_budget: to_string failed");
        r#"{"error":"Serialization failed"}"#.to_string()
    });

    // structuredContent: the new envelope (machine-readable) carrying
    // hits + budget metadata (+ the abstention signal when provided).
    let mut structured = match budgeted_hits {
        Value::Array(arr) => json!({
            "hits": arr,
            "byte_count": byte_count,
            "truncated": truncated,
        }),
        other => json!({
            "hits": other,
            "byte_count": byte_count,
            "truncated": truncated,
        }),
    };
    if let (Some((abstained, reason)), Some(map)) = (abstention, structured.as_object_mut()) {
        map.insert("abstained".to_string(), json!(abstained));
        map.insert(
            "abstention_reason".to_string(),
            match reason {
                Some(code) => json!(code),
                None => Value::Null,
            },
        );
    }

    json!({
        "content": [{"type": "text", "text": text}],
        "structuredContent": structured,
    })
}

/// Human-readable name of a JSON value's type, for actionable error messages
/// that distinguish an absent field from a present-but-wrong-typed one.
pub(crate) fn json_value_type_name(val: &Value) -> &'static str {
    match val {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

pub(crate) fn error_content(msg: impl Into<String>) -> Value {
    json!({"isError": true, "content": [{"type": "text", "text": msg.into()}]})
}

/// ERR-MCP-01: render a domain `Error` as an isError tool result whose
/// `content[0].text` carries the full JSON-RPC error object
/// (`{code, message, data{code, retriable, hint}}`) — the same envelope the
/// JSON-RPC error channel uses (docs/api/ERROR_HANDLING.md §6.3), so LLM
/// clients can branch on `code`/`retriable` programmatically instead of
/// parsing free-form "Tool Error: ..." strings.
pub(crate) fn error_content_vanta(e: vantadb::Error) -> Value {
    error_content(crate::error::McpError::from(e).to_json().to_string())
}

/// API-04: render an `McpError` (not-found, validation guard, transfer
/// limit, internal) as an isError tool result carrying the same JSON envelope
/// as `error_content_vanta`. Used for domain rejections that are not
/// `vantadb::Error`s, so every canonical-surface failure exposes
/// `{code, message, data{code, retriable}}` to the LLM client.
pub(crate) fn error_content_mcp(e: crate::error::McpError) -> Value {
    error_content(e.to_json().to_string())
}

/// MCP-39: budget a JSON value to fit within `byte_budget` bytes.
///
/// Returns the (possibly truncated) JSON value, a `truncated` flag, and the
/// final byte size. Truncation pops trailing elements from the *first* array
/// at the value's top level (the conventional shape for list/search tool
/// responses — `{records: [...]}`, `{hits: [...]}`). When no top-level array
/// is present, the value is returned intact and `truncated=false` even if it
/// exceeds the budget (the caller is expected to wrap a sized envelope).
///
/// This is the single chokepoint used by `memory_list`, `search_multi`, and
/// future list-shaped tools, so the truncation policy stays consistent across
/// the tool surface (pre-mortem: shapes distintos → helper genérico).
pub(crate) fn budget_value<T: Serialize>(value: &T, byte_budget: usize) -> (Value, bool, usize) {
    let serialized: Value = match serde_json::to_value(value) {
        Ok(v) => v,
        Err(_) => {
            // Fallback: hand the caller the original serialized form as a
            // string so the envelope still carries some signal rather than
            // dropping the response entirely.
            let raw = serialize_content(value);
            let size = raw.len();
            return (Value::String(raw), false, size);
        }
    };

    // Compute the candidate size. We always include the top-level object's
    // outer braces and key names in the budget check; the truncation only
    // touches array contents.
    let mut current = serialized.clone();
    let size_of = |v: &Value| -> usize { serde_json::to_string(v).map(|s| s.len()).unwrap_or(0) };
    let mut total_size = size_of(&current);
    if total_size <= byte_budget {
        return (current, false, total_size);
    }

    // Truncation path: pop trailing array elements until we fit. Two
    // shapes are supported:
    //  - top-level object with an array-valued key (e.g. `{records: [...]}`)
    //  - top-level array (e.g. raw `Vec<SearchHit>`)
    // In both cases the *first* array is the truncation target.
    let array_key: Option<String> = if let Value::Object(map) = &current {
        map.iter()
            .find_map(|(k, v)| if v.is_array() { Some(k.clone()) } else { None })
    } else {
        None
    };
    if current.is_array() || array_key.is_some() {
        loop {
            total_size = size_of(&current);
            if total_size <= byte_budget {
                break;
            }
            let popped = if current.is_array() {
                if let Value::Array(items) = &mut current {
                    if !items.is_empty() {
                        items.pop();
                        true
                    } else {
                        false
                    }
                } else {
                    false
                }
            } else if let Some(key) = array_key.as_ref() {
                if let Some(map) = current.as_object_mut() {
                    match map.get_mut(key) {
                        Some(Value::Array(items)) if !items.is_empty() => {
                            items.pop();
                            true
                        }
                        Some(Value::Array(items)) if items.is_empty() => {
                            // Empty array → drop the key so the response
                            // shape stays consistent (no `{records: []}` if
                            // we truncated everything).
                            map.remove(key);
                            true
                        }
                        _ => false,
                    }
                } else {
                    false
                }
            } else {
                false
            };
            if !popped {
                break;
            }
        }
        return (current, true, total_size);
    }

    // No top-level array to truncate; report size honestly. The caller
    // decides whether to escalate (e.g. via a tool-specific `next_cursor`).
    (current, false, total_size)
}

/// MCP-39: Apply output budgeting to a list-shaped response, returning a
/// consistent envelope `{items, next_cursor, byte_count, truncated}`.
///
/// This is a thin wrapper around `budget_value` that:
/// - Accepts a collection of items and an optional cursor
/// - Builds the envelope with the items array under the given `items_key`
/// - Applies byte budget truncation (popping trailing items)
/// - Preserves `next_cursor` so pagination continues correctly after truncation
/// - Returns the budgeted envelope, the `truncated` flag, and the final byte count
///
/// The envelope shape matches both `memory_list` (items_key="records") and
/// `search_multi` (items_key="hits") for consistent client handling.
pub(crate) fn apply_output_budget<T: Serialize>(
    items: &T,
    byte_budget: usize,
    next_cursor: Option<usize>,
    items_key: &str,
) -> (Value, bool, usize) {
    let envelope = json!({
        items_key: items,
        "next_cursor": next_cursor,
    });
    let (budgeted, truncated, byte_count) = budget_value(&envelope, byte_budget);
    (budgeted, truncated, byte_count)
}

/// Stream a namespace's records page-by-page, invoking `f` on each record.
/// Never materializes the full namespace: at most `config.max_list_limit`
/// records are in memory at once (ERR-021: large namespaces OOM'd the server
/// when stats/list/delete collected the whole set into a Vec per call).
/// Returns the total number of records visited.
pub(crate) fn for_each_record(
    embedded: &vantadb::Embedded,
    namespace: &str,
    config: &McpConfig,
    mut f: impl FnMut(&vantadb::sdk::MemoryRecord),
) -> Result<usize, String> {
    let mut count = 0usize;
    let mut cursor: Option<usize> = None;
    loop {
        let options = vantadb::sdk::MemoryListOptions {
            limit: config.max_list_limit,
            cursor,
            #[allow(deprecated)]
            filters: vantadb::sdk::MemoryMetadata::new(),
            filter_ops: None,
            exclude_superseded: false,
            // SCH-03 temporal params: not exposed here (SCH-07).
            as_of_ms: None,
            valid_window: None,
            include_quarantined: true,
            min_confidence: None,
        };
        match embedded.list(namespace, options) {
            Ok(page) => {
                if page.records.is_empty() {
                    break;
                }
                for record in &page.records {
                    f(record);
                }
                count += page.records.len();
                match page.next_cursor {
                    Some(next) => cursor = Some(next),
                    None => break,
                }
            }
            Err(e) => return Err(format!("{}", e)),
        }
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `validate_search_profile` delegates parsing to `SearchProfileConfig`'s
    /// Deserialize (single source of truth) and enforces explicit bounds.
    #[test]
    fn validate_search_profile_parses_and_bounds() {
        use serde_json::json;
        let config = McpConfig::default();

        let ok = json!({"mode": "keyword", "rrf_k": 30, "candidate_k": 64});
        let profile = validate_search_profile(ok.as_object().unwrap(), &config)
            .expect("valid profile should parse");
        assert_eq!(profile.mode, vantadb::sdk::SearchProfileMode::Keyword);
        assert_eq!(profile.rrf_k, Some(30));
        assert_eq!(profile.candidate_k, Some(64));

        // Empty object → serde defaults (mode Hybrid, None rrf/candidate).
        let empty = json!({});
        let profile = validate_search_profile(empty.as_object().unwrap(), &config)
            .expect("empty profile should default to hybrid");
        assert_eq!(profile.mode, vantadb::sdk::SearchProfileMode::Hybrid);
        assert_eq!(profile.rrf_k, None);

        // Unknown mode → serde enum error with a search_profile prefix.
        let bad_mode = json!({"mode": "bogus"});
        let err = validate_search_profile(bad_mode.as_object().unwrap(), &config).unwrap_err();
        assert!(
            err.message.contains("search_profile"),
            "mode error should name search_profile, got: {}",
            err.message
        );

        // rrf_k = 0 is degenerate (RRF would divide by zero-ish) → rejected.
        let bad_k = json!({"mode": "hybrid", "rrf_k": 0});
        let err = validate_search_profile(bad_k.as_object().unwrap(), &config).unwrap_err();
        assert!(
            err.message.contains("rrf_k"),
            "rrf_k error should name the field, got: {}",
            err.message
        );

        // candidate_k over the budget is a memory-inflation risk → rejected.
        let big_candidate = json!({"mode": "hybrid", "candidate_k": config.max_candidate_k + 1});
        let err = validate_search_profile(big_candidate.as_object().unwrap(), &config).unwrap_err();
        assert!(
            err.message.contains("candidate_k"),
            "candidate_k error should name the field, got: {}",
            err.message
        );
    }

    /// `parse_metadata` used to silently drop non-scalar metadata values
    /// (array/object/null), which turned a filter into no filter and returned
    /// a superset of results. The core CAN filter lists and null
    /// (`Value::List*` / `Null` with strict equality), so the MCP must
    /// delegate them — mirroring the Python binding's `py_any_to_value`.
    /// Only JSON objects (no `Value` variant) and mixed-type arrays are
    /// rejected explicitly.
    #[test]
    fn parse_metadata_delegates_lists_and_null_rejects_objects() {
        use serde_json::json;

        // Lists and null are delegable to the core.
        let delegable = json!({
            "tags": ["a", "b"],
            "counts": [1, 2],
            "ratios": [1.5, 2.5],
            "flags": [true, false],
            "empty": [],
            "flag": null,
            "s": "x", "b": true, "i": 42, "f": 1.5
        });
        let meta = parse_metadata(delegable.as_object().unwrap())
            .expect("lists, null, and scalars must be accepted");
        assert_eq!(
            meta.get("tags"),
            Some(&vantadb::sdk::Value::ListString(vec![
                "a".to_string(),
                "b".to_string()
            ]))
        );
        assert_eq!(
            meta.get("counts"),
            Some(&vantadb::sdk::Value::ListInt(vec![1, 2]))
        );
        assert_eq!(
            meta.get("ratios"),
            Some(&vantadb::sdk::Value::ListFloat(vec![1.5, 2.5]))
        );
        assert_eq!(
            meta.get("flags"),
            Some(&vantadb::sdk::Value::ListBool(vec![true, false]))
        );
        assert_eq!(
            meta.get("empty"),
            Some(&vantadb::sdk::Value::ListString(Vec::new()))
        );
        assert_eq!(meta.get("flag"), Some(&vantadb::sdk::Value::Null));
        assert_eq!(meta.len(), 10);

        // Objects cannot be represented by Value → explicit error.
        let object_value = json!({"nested": {"a": 1}});
        let object = object_value.as_object().unwrap();
        let object_err = parse_metadata(object).unwrap_err();
        assert!(
            object_err.message.contains("nested"),
            "object metadata must error naming the key, got: {}",
            object_err.message
        );

        // Mixed-type arrays cannot be represented either.
        let mixed_value = json!({"tags": ["a", 1]});
        let mixed = mixed_value.as_object().unwrap();
        let mixed_err = parse_metadata(mixed).unwrap_err();
        assert!(
            mixed_err.message.contains("tags"),
            "mixed array metadata must error naming the key, got: {}",
            mixed_err.message
        );

        // Scalars are still accepted (regression guard).
        let scalars_value = json!({"s": "x", "b": true, "i": 42, "f": 1.5});
        let scalars = scalars_value.as_object().unwrap();
        let scalars_meta = parse_metadata(scalars).expect("scalar metadata is supported");
        assert_eq!(scalars_meta.len(), 4);
    }

    /// MCP-39: `budget_value` returns the value intact when it already fits
    /// inside the byte budget, and reports `truncated=false` with the real
    /// serialized size.
    #[test]
    fn budget_value_fits_without_truncation() {
        use serde_json::json;
        let value = json!({"records": [{"k": "a"}, {"k": "b"}]});
        let (out, truncated, size) = budget_value(&value, 1024);
        assert!(!truncated, "small payload should not be truncated");
        assert_eq!(out, value);
        assert!(size > 0 && size <= 1024);
    }

    /// MCP-39: when the payload exceeds the budget, `budget_value` pops
    /// trailing array elements until it fits and reports `truncated=true`.
    /// After truncation the envelope key is dropped if the array is empty
    /// (so consumers never see `{records: []}` after a hard-truncation).
    #[test]
    fn budget_value_truncates_trailing_array() {
        use serde_json::json;
        // Build a payload where each item is ~1KB so 5 items > 2KB budget.
        let big_item = "x".repeat(1024);
        let value = json!({
            "records": [
                {"k": big_item.clone()},
                {"k": big_item.clone()},
                {"k": big_item.clone()},
                {"k": big_item.clone()},
                {"k": big_item.clone()},
            ]
        });
        let (out, truncated, size) = budget_value(&value, 2 * 1024);
        assert!(truncated, "payload > budget must be flagged truncated");
        assert!(
            size <= 2 * 1024,
            "truncated payload must fit, got {size} bytes"
        );
        // The remaining array should be smaller than the original 5.
        let arr_len = out
            .get("records")
            .and_then(Value::as_array)
            .map(|a| a.len())
            .unwrap_or(0);
        assert!(arr_len < 5, "truncation should reduce array, got {arr_len}");
    }

    /// MCP-39: when the value has no top-level array, the helper returns it
    /// intact (no synthetic truncation policy). Callers wrapping a list-shaped
    /// response are responsible for shaping the value with an array key.
    #[test]
    fn budget_value_no_array_passthrough() {
        use serde_json::json;
        let value = json!({"count": 1, "namespaces": ["a", "b", "c"]});
        // The helper looks at the *first* top-level array, which here is
        // "namespaces". Use a tiny budget so it truncates "namespaces".
        let (out, truncated, _) = budget_value(&value, 20);
        assert!(
            truncated,
            "tiny budget should force truncation of first array"
        );
        let arr_len = out
            .get("namespaces")
            .and_then(Value::as_array)
            .map(|a| a.len())
            .unwrap_or(0);
        assert!(arr_len < 3, "should pop some entries, got {arr_len}");
    }

    /// MCP-39: `text_content_hits_with_budget` keeps the `content[0].text`
    /// payload as a raw hits array (back-compat) while the budget metadata
    /// rides on `structuredContent` only.
    #[test]
    fn text_content_hits_with_budget_keeps_text_as_array() {
        let hits = serde_json::json!([
            {"record": {"key": "a"}, "score": 0.9},
            {"record": {"key": "b"}, "score": 0.5},
        ]);
        let envelope = text_content_hits_with_budget(&hits, 10 * 1024, None);
        let text = envelope["content"][0]["text"].as_str().unwrap();
        // Text payload must parse as a JSON array (preserved shape).
        let parsed: serde_json::Value = serde_json::from_str(text).unwrap();
        assert!(
            parsed.is_array(),
            "text must stay a JSON array, got {parsed}"
        );
        assert_eq!(parsed.as_array().unwrap().len(), 2);
        // structuredContent carries the new envelope.
        assert_eq!(
            envelope["structuredContent"]["hits"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        assert_eq!(envelope["structuredContent"]["truncated"], false);
        assert!(
            envelope["structuredContent"]["byte_count"]
                .as_u64()
                .unwrap()
                > 0
        );
        // No abstention → the historic envelope shape is untouched.
        assert!(envelope["structuredContent"]["abstained"].is_null());
    }

    /// SCH-07: when an abstention signal is provided, the structured envelope
    /// carries `abstained` + the stable `abstention_reason` code.
    #[test]
    fn text_content_hits_with_budget_carries_abstention_signal() {
        let hits = serde_json::json!([]);
        let envelope = text_content_hits_with_budget(
            &hits,
            10 * 1024,
            Some((true, Some("no_candidates_above_threshold"))),
        );
        assert_eq!(envelope["structuredContent"]["abstained"], true);
        assert_eq!(
            envelope["structuredContent"]["abstention_reason"],
            "no_candidates_above_threshold"
        );
        // Text payload stays the raw (empty) hits array.
        assert_eq!(envelope["content"][0]["text"], "[]");
    }

    /// MCP-39: when the hits array exceeds the byte budget, the helper
    /// trims trailing entries and flips `truncated=true`. The text payload
    /// reflects the trimmed array.
    #[test]
    fn text_content_hits_with_budget_trims_when_oversize() {
        let big = "x".repeat(512);
        let hits = serde_json::json!([
            {"record": {"key": "a", "payload": big.clone()}},
            {"record": {"key": "b", "payload": big.clone()}},
            {"record": {"key": "c", "payload": big.clone()}},
        ]);
        let envelope = text_content_hits_with_budget(&hits, 600, None);
        assert_eq!(envelope["structuredContent"]["truncated"], true);
        let text = envelope["content"][0]["text"].as_str().unwrap();
        let parsed: serde_json::Value = serde_json::from_str(text).unwrap();
        assert!(parsed.is_array());
        assert!(
            parsed.as_array().unwrap().len() < 3,
            "expected some entries to be popped, got {}",
            parsed.as_array().unwrap().len()
        );
    }

    /// MCP-34: trust-boundary guards — `validate_path_segment` rejects any
    /// path separators (it's a single segment), while `validate_safe_path`
    /// allows '/' (real paths have it) but blocks '..' and '\'. Use the
    /// right one for the right field; the wrong call either locks out
    /// legitimate inputs (snapshots with '/') or lets a traversal through
    /// (paths with '..').
    #[test]
    fn validate_path_segment_rejects_all_path_separators() {
        let max_len = 512;
        for bad in [
            "/",                 // absolute root
            "\\",                // windows separator
            "..",                // parent dir
            ".",                 // current dir
            "snap/../etc",       // hidden traversal
            "snap\\..\\windows", // hidden traversal (windows flavor)
        ] {
            let err = validate_path_segment(bad, "name", max_len)
                .expect_err("path-segment input must be rejected");
            assert!(
                err.message.contains("plain identifier"),
                "error must name the path-segment rule, got: {} (input {bad:?})",
                err.message
            );
        }
        // Sanity: a clean path segment still passes.
        validate_path_segment("snap-2026-08-29", "name", max_len)
            .expect("plain identifier should pass");
        // Sanity: namespaces (which legitimately contain '/') keep using the
        // permissive validate_identifier — this regression guard documents
        // the split so the surface doesn't collapse them later.
        validate_identifier("mmd/s1/history", "namespace", 256)
            .expect("namespaces may contain '/'");
    }

    #[test]
    fn validate_path_segment_platform_specific_names() {
        #[cfg(windows)]
        for bad in ["C:example", "file:stream", "name.", "name "] {
            let error = validate_path_segment(bad, "name", 512).expect_err("unsafe name");
            assert!(error.message.contains("plain identifier"), "{bad:?}");
        }
        #[cfg(unix)]
        for good in ["C:example", "file:stream", "name.", "name "] {
            validate_path_segment(good, "name", 512).expect("valid Unix name");
        }
    }

    #[test]
    fn validate_safe_path_allows_slash_blocks_traversal() {
        let max_len = 4096;
        // Legitimate relative paths pass.
        for ok in [
            "./local/file.vdbdump",
            "abs/path/to/file.vdbdump",
            "simple.bin",
            "a/b/c/d/e.vdbdump",
        ] {
            validate_safe_path(ok, "path", max_len)
                .unwrap_or_else(|e| panic!("{ok:?} should pass, got error: {}", e.message));
        }
        // '..' segments, '\', null bytes, and ABSOLUTE paths (FIND-1043:
        // POSIX root, Windows drive absolute/drive-relative, UNC) rejected.
        for bad in [
            "../escape",
            "a/../../escape",
            "a\\b\\..",
            "has\\backslash",
            "with\0null",
            "/abs/../../etc",
            "/etc/passwd",
            "//server/share/file.bin",
            "C:/Users/x/file.bin",
            "C:evil.bin",
            "c:/windows/win.ini",
        ] {
            let err =
                validate_safe_path(bad, "path", max_len).expect_err("unsafe path must be rejected");
            // null-byte rejection is delegated to validate_identifier and
            // surfaces its own message; everything else names the safe-path
            // rule. Both are MCP-34 trust-boundary errors.
            assert!(
                err.message.contains("safe filesystem path") || err.message.contains("null byte"),
                "error must name a trust-boundary rule, got: {} (input {bad:?})",
                err.message
            );
        }
    }

    /// MCP-39: `apply_output_budget` returns envelope with items, next_cursor,
    /// byte_count, truncated when payload fits in budget.
    #[test]
    fn apply_output_budget_fits_without_truncation() {
        let items = vec![json!({"k": "a"}), json!({"k": "b"})];
        let (envelope, truncated, byte_count) =
            apply_output_budget(&items, 1024, Some(42), "records");
        assert!(!truncated, "small payload should not be truncated");
        assert_eq!(envelope["next_cursor"], 42);
        assert!(envelope["records"].as_array().unwrap().len() == 2);
        assert!(byte_count > 0 && byte_count <= 1024);
    }

    /// MCP-39: `apply_output_budget` truncates trailing items when over budget
    /// and preserves next_cursor for pagination continuity.
    #[test]
    fn apply_output_budget_truncates_and_preserves_cursor() {
        let big = "x".repeat(512);
        let items = vec![
            json!({"key": "a", "payload": big.clone()}),
            json!({"key": "b", "payload": big.clone()}),
            json!({"key": "c", "payload": big.clone()}),
        ];
        // Budget small enough to force truncation of at least one item
        let (envelope, truncated, byte_count) =
            apply_output_budget(&items, 600, Some(100), "records");
        assert!(truncated, "payload > budget must be flagged truncated");
        assert!(
            byte_count <= 600,
            "truncated payload must fit, got {byte_count} bytes"
        );
        assert_eq!(
            envelope["next_cursor"], 100,
            "next_cursor must be preserved"
        );
        let remaining = envelope["records"].as_array().unwrap().len();
        assert!(
            remaining < 3,
            "truncation should reduce array, got {remaining}"
        );
    }

    /// MCP-39: `apply_output_budget` works with "hits" key (search_multi shape)
    /// and None cursor.
    #[test]
    fn apply_output_budget_hits_key_with_none_cursor() {
        let items = vec![
            json!({"id": "1", "score": 0.9}),
            json!({"id": "2", "score": 0.5}),
        ];
        let (envelope, truncated, byte_count) = apply_output_budget(&items, 1024, None, "hits");
        assert!(!truncated);
        assert!(envelope["next_cursor"].is_null());
        assert_eq!(envelope["hits"].as_array().unwrap().len(), 2);
        assert!(byte_count > 0);
    }

    /// MCP-39: when budget is too small for even one item, envelope has empty
    /// items array and truncated=true (hard truncation).
    #[test]
    fn apply_output_budget_hard_truncation_empty_array() {
        let items = vec![json!({"key": "a", "data": "x".repeat(100)})];
        // 50 bytes - smaller than the envelope overhead
        let (envelope, truncated, byte_count) = apply_output_budget(&items, 50, Some(0), "records");
        assert!(truncated);
        // The records key should be dropped entirely when array is emptied
        assert!(
            envelope.get("records").is_none() || envelope["records"].as_array().unwrap().is_empty()
        );
        assert!(byte_count <= 50);
    }
}
