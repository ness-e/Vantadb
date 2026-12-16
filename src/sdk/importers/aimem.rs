//! AIMEM memory bundle → VantaDB importer.
//!
//! [AIMEM](https://datatracker.ietf.org/doc/draft-vu-aimem-bundle/) is the
//! IETF memory interchange bundle (`draft-vu-aimem-bundle-00`, 2026-06-14): a
//! self-contained JSON document of chunks, edges, entities and chunk-entity
//! links, with an envelope checksum (JCS + sha256, §2.8) and an optional
//! COSE_Sign1 detached signature (§5.3).
//!
//! Fidelity highlights:
//! - chunks map to records keyed by their URN, idempotent on
//!   `(producer, local)` per §2.9;
//! - the envelope checksum is verified before mapping (mismatch → error,
//!   the spec's 409 equivalent); a bundle without it is accepted (declared);
//! - the per-chunk `content_hash` is verified; a mismatch skips the chunk and
//!   is counted (`chunk.content_hash_mismatch`);
//! - edges / entities / chunk-entity links are preserved as JSON text on the
//!   chunk record they relate to (v2 has no graph fields), unresolved
//!   endpoints are counted;
//! - embeddings are dropped and counted: they are base64 little-endian f32
//!   (§2.7), `base64` is a `server`-only dependency of this crate, and the
//!   embedding model cannot be validated here — §2.7 explicitly allows a
//!   Consumer to drop them with a structured warning;
//! - the COSE signature is **not** verified: signing is delegated
//!   (FIND-309), and this importer never pretends a signature was checked.
//!
//! Mapping table and declared limits: `docs/api/MEMORY_INTERCHANGE_FORMAT.md`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::Value as JsonValue;
use sha2::{Digest, Sha256};

use super::{
    base_line, insert_meta, parse_json, preserve_unknown, read_source_file, scoped_namespace,
    string_field, timestamp_ms, Conversion, ConversionStats,
};
use crate::error::{Error, Result};
use crate::sdk::types::Value;

/// Chunk fields with a dedicated destination. Everything else survives under
/// `aimem.<field>` (`memory_type`, `zone`, `is_pinned`, `tags`, … included).
const CHUNK_CONSUMED: &[&str] = &["id", "content", "content_hash", "created_at", "embedding"];

/// Accepted bundle discriminators (the legacy name is allowed by §2.1).
const FORMAT_NAMES: &[&str] = &["aimem-bundle", "memoryai-bundle"];

/// Convert an AIMEM bundle (JSON text) into v2 interchange lines.
pub fn convert_str(source: &str) -> Result<Conversion> {
    let root = parse_json(source)?;
    let obj = root.as_object().ok_or_else(|| Error::Validation {
        field: "root".into(),
        reason: "expected an AIMEM bundle object (`format: aimem-bundle`)".into(),
    })?;

    match obj.get("format").and_then(JsonValue::as_str) {
        Some(name) if FORMAT_NAMES.contains(&name) => {}
        Some(other) => {
            return Err(Error::Validation {
                field: "format".into(),
                reason: format!(
                    "unsupported bundle format '{other}'; expected one of {FORMAT_NAMES:?}"
                ),
            })
        }
        None => {
            return Err(Error::Validation {
                field: "format".into(),
                reason: "missing bundle discriminator; expected `format: aimem-bundle`".into(),
            })
        }
    }
    let version = match obj.get("version") {
        Some(JsonValue::String(s)) => s.clone(),
        Some(JsonValue::Number(n)) => n.to_string(),
        _ => String::new(),
    };
    if version != "1" {
        return Err(Error::Validation {
            field: "version".into(),
            reason: format!(
                "unsupported AIMEM bundle version '{version}'; a v1 consumer accepts only \"1\""
            ),
        });
    }
    let mut stats = ConversionStats::default();
    verify_checksum(obj)?;
    if obj.get("checksum").is_none() {
        // Envelope-level droppable metadata: the discard map is the only
        // signal channel (same precedent as Zep's root artifact groups).
        stats.discard("bundle.checksum_missing");
    }

    let scope = string_field(obj, &["tenant_id"]).or_else(|| string_field(obj, &["producer"]));
    let namespace = scoped_namespace("aimem", scope.as_deref());
    let mut lines = Vec::new();
    // Chunk URN → index in `lines` (URN idempotency, §2.9).
    let mut index: BTreeMap<String, usize> = BTreeMap::new();

    if let Some(chunks) = obj.get("chunks").and_then(JsonValue::as_array) {
        for item in chunks {
            let Some(chunk) = item.as_object() else {
                stats.skipped += 1;
                continue;
            };
            let Some(id) = string_field(chunk, &["id"]) else {
                stats.skipped += 1;
                continue;
            };
            // Content is kept verbatim (not trimmed): `content_hash` is defined
            // over the UTF-8 bytes of the original string (§2.2).
            let Some(content) = chunk
                .get("content")
                .and_then(JsonValue::as_str)
                .filter(|text| !text.trim().is_empty())
            else {
                stats.skipped += 1;
                continue;
            };
            // §2.2: consumers MUST verify content_hash and reject on mismatch.
            if let Some(declared) = chunk.get("content_hash").and_then(JsonValue::as_str) {
                let actual = format!("sha256:{}", sha256_hex(content.as_bytes()));
                if actual != declared {
                    stats.discard("chunk.content_hash_mismatch");
                    stats.skipped += 1;
                    continue;
                }
            }

            if index.contains_key(&id) {
                // Duplicate URN inside one bundle: first wins, counted.
                stats.discard("chunk.duplicate_id");
                stats.skipped += 1;
                continue;
            }

            let created_at_ms = chunk.get("created_at").and_then(timestamp_ms).unwrap_or(0);
            let mut line = base_line(
                namespace.clone(),
                id.clone(),
                content.to_string(),
                created_at_ms,
                created_at_ms,
            );
            line.metadata
                .insert("source".to_string(), Value::String("aimem".to_string()));
            line.metadata
                .insert("source_id".to_string(), Value::String(id.clone()));

            if chunk.get("embedding").is_some_and(|v| !v.is_null()) {
                stats.discard("chunk.embedding");
                if let Some(model) = obj.get("embedding_model") {
                    insert_meta(&mut line.metadata, "aimem.embedding_model", model);
                }
                if let Some(dim) = obj.get("embedding_dim") {
                    insert_meta(&mut line.metadata, "aimem.embedding_dim", dim);
                }
            }
            preserve_unknown(
                chunk,
                CHUNK_CONSUMED,
                &[],
                "aimem",
                &mut line.metadata,
                &mut stats,
            );

            index.insert(id, lines.len());
            lines.push(line);
            stats.converted += 1;
        }
    }

    attach_edges(obj.get("edges"), &index, &mut lines, &mut stats);
    attach_entities(
        obj.get("entities"),
        obj.get("chunk_entities"),
        &index,
        &mut lines,
        &mut stats,
    );

    Ok(Conversion { lines, stats })
}

/// Convert an AIMEM bundle file into v2 interchange lines.
pub fn convert_file(path: impl AsRef<Path>) -> Result<Conversion> {
    convert_str(&read_source_file(path.as_ref())?)
}

/// Preserve each edge on its source chunk (as JSON text) and count endpoints
/// that do not resolve to a converted chunk.
fn attach_edges(
    edges: Option<&JsonValue>,
    index: &BTreeMap<String, usize>,
    lines: &mut [crate::sdk::types::MemoryExportLine],
    stats: &mut ConversionStats,
) {
    let Some(edges) = edges.and_then(JsonValue::as_array) else {
        return;
    };
    let mut by_source: BTreeMap<String, Vec<JsonValue>> = BTreeMap::new();
    for edge in edges {
        let Some(edge) = edge.as_object() else {
            stats.discard("edge.invalid");
            continue;
        };
        let source_id = string_field(edge, &["source_id"]);
        let target_id = string_field(edge, &["target_id"]);
        match source_id {
            Some(source_id) if index.contains_key(&source_id) => {
                if target_id
                    .as_ref()
                    .is_none_or(|target| !index.contains_key(target))
                {
                    stats.discard("edge.target_unresolved");
                }
                by_source
                    .entry(source_id)
                    .or_default()
                    .push(JsonValue::Object(edge.clone()));
            }
            _ => stats.discard("edge.source_unresolved"),
        }
    }
    for (source_id, edges) in by_source {
        if let Some(slot) = index.get(&source_id) {
            lines[*slot].metadata.insert(
                "aimem.graph.edges".to_string(),
                Value::String(JsonValue::Array(edges).to_string()),
            );
        }
    }
}

/// Preserve entity links on their chunk (as JSON text of the entity objects)
/// and count links/entities with no destination.
fn attach_entities(
    entities: Option<&JsonValue>,
    chunk_entities: Option<&JsonValue>,
    index: &BTreeMap<String, usize>,
    lines: &mut [crate::sdk::types::MemoryExportLine],
    stats: &mut ConversionStats,
) {
    let entity_by_id: BTreeMap<String, JsonValue> = entities
        .and_then(JsonValue::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let id = item.get("id")?.as_str()?.to_string();
                    Some((id, item.clone()))
                })
                .collect()
        })
        .unwrap_or_default();
    let mut linked: BTreeSet<String> = BTreeSet::new();
    let mut by_chunk: BTreeMap<String, Vec<JsonValue>> = BTreeMap::new();
    for link in chunk_entities
        .and_then(JsonValue::as_array)
        .into_iter()
        .flatten()
    {
        let chunk_id = link.get("chunk_id").and_then(JsonValue::as_str);
        let entity_id = link.get("entity_id").and_then(JsonValue::as_str);
        let (Some(chunk_id), Some(entity_id)) = (chunk_id, entity_id) else {
            stats.discard("chunk_entity.invalid");
            continue;
        };
        if !index.contains_key(chunk_id) {
            stats.discard("chunk_entity.chunk_unresolved");
            continue;
        }
        let Some(entity) = entity_by_id.get(entity_id) else {
            stats.discard("chunk_entity.entity_unresolved");
            continue;
        };
        linked.insert(entity_id.to_string());
        by_chunk
            .entry(chunk_id.to_string())
            .or_default()
            .push(entity.clone());
    }
    for (chunk_id, entities) in by_chunk {
        if let Some(slot) = index.get(&chunk_id) {
            lines[*slot].metadata.insert(
                "aimem.graph.entities".to_string(),
                Value::String(JsonValue::Array(entities).to_string()),
            );
        }
    }
    // Entities with no chunk link have no v2 destination: counted, not silent.
    stats.discard_many(
        "entity.unlinked",
        entity_by_id
            .keys()
            .filter(|id| !linked.contains(*id))
            .count(),
    );
}

/// Verify the envelope checksum (§2.8): remove `checksum`, canonicalize
/// (RFC 8785 JCS), sha256, compare with `sha256:<hex>`.
///
/// A bundle without `checksum` is tolerated (declared) and reported by the
/// caller as `bundle.checksum_missing`; a non-string checksum is malformed and
/// rejected.
fn verify_checksum(obj: &serde_json::Map<String, JsonValue>) -> Result<()> {
    let declared = match obj.get("checksum") {
        None => return Ok(()),
        Some(JsonValue::String(declared)) => declared,
        Some(other) => {
            return Err(Error::Validation {
                field: "checksum".into(),
                reason: format!("checksum must be a `sha256:<hex>` string, got {other}"),
            })
        }
    };
    let mut unsigned = obj.clone();
    unsigned.remove("checksum");
    let canonical = canonical_json(&JsonValue::Object(unsigned));
    let actual = format!("sha256:{}", sha256_hex(canonical.as_bytes()));
    if actual != *declared {
        return Err(Error::Validation {
            field: "checksum".into(),
            reason: format!(
                "AIMEM bundle checksum mismatch: declared {declared}, computed {actual}"
            ),
        });
    }
    Ok(())
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut hex = String::with_capacity(64);
    for byte in digest {
        hex.push_str(&format!("{byte:02x}"));
    }
    hex
}

/// RFC 8785 (JCS) serialization.
///
/// Numbers follow ECMAScript for the shapes memory bundles use ([`es_number`]);
/// magnitudes outside `[1e-6, 1e21)` may still pick a different notation, which
/// surfaces as a checksum mismatch (fail-closed), never a silent accept.
fn canonical_json(value: &JsonValue) -> String {
    let mut out = String::new();
    write_canonical(value, &mut out);
    out
}

fn write_canonical(value: &JsonValue, out: &mut String) {
    match value {
        JsonValue::Null => out.push_str("null"),
        JsonValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        JsonValue::Number(n) => out.push_str(&es_number(n)),
        JsonValue::String(s) => write_json_string(s, out),
        JsonValue::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_canonical(item, out);
            }
            out.push(']');
        }
        JsonValue::Object(map) => {
            let mut entries: Vec<(&String, &JsonValue)> = map.iter().collect();
            entries.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
            out.push('{');
            for (i, (key, val)) in entries.into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_json_string(key, out);
                out.push(':');
                write_canonical(val, out);
            }
            out.push('}');
        }
    }
}

/// Minimal JSON string escaping (same output as `JSON.stringify` for the
/// characters Rust strings can hold).
fn write_json_string(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// ECMAScript `Number::toString` for the shapes memory bundles use: shortest
/// round-trip digits, integral floats without the `.0` ryu keeps (`1.0` → `1`),
/// `-0` rendered as `0`, and a `+` sign on positive exponents (`1e21` →
/// `1e+21`). Exotic magnitudes may still choose a different notation than
/// ECMAScript; that is a declared limit and fails closed (checksum mismatch).
fn es_number(n: &serde_json::Number) -> String {
    let raw = n.to_string();
    if raw == "-0.0" {
        return "0".to_string();
    }
    if let Some((mantissa, exponent)) = raw.split_once('e') {
        let sign = if exponent.starts_with('-') { "" } else { "+" };
        return format!("{mantissa}e{sign}{exponent}");
    }
    match raw.strip_suffix(".0") {
        Some(integral) => integral.to_string(),
        None => raw,
    }
}
