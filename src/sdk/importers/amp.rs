//! AMP (Agent Memory Protocol) → VantaDB importer.
//!
//! AMP is a Markdown-first, graph-native memory format
//! (<https://github.com/agentmemoryprotocol/agentmemoryprotocol>, spec v0.1):
//! a memory *store* is a directory of node files, and every node is one
//! Markdown file with YAML frontmatter (`spec/02-memory-nodes.md`). This
//! importer converts **one node file** per call — a store is imported node by
//! node, the same per-file contract as the Markdown lane
//! (`vanta_memory::seed::md_import`).
//!
//! Fidelity highlights:
//! - `id` becomes the key (fallback: `amp-<xxh3>` content key);
//! - `created`/`modified` map to the v2 timestamps; `scope` scopes the
//!   namespace (`amp/<scope>`);
//! - in-range `confidence` maps to the v2 confidence field; out-of-range
//!   values are preserved as metadata and counted (the transport rejects them);
//! - `[[wiki-links]]` from the body plus the frontmatter `links` list are
//!   preserved in order under `amp.links`;
//! - frontmatter lines the small YAML subset does not understand are kept
//!   verbatim under `amp.frontmatter_raw` (never silently dropped).
//!
//! Mapping table and declared limits: `docs/api/MEMORY_INTERCHANGE_FORMAT.md`.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value as JsonValue;

use super::{
    base_line, content_key, insert_meta, read_source_file, scoped_namespace, timestamp_ms,
    Conversion, ConversionStats,
};
use crate::error::Result;
use crate::sdk::types::Value;

/// Frontmatter keys with a dedicated v2 destination or special handling (the
/// rest is preserved under `amp.<key>` by the generic loop).
const CONSUMED: &[&str] = &["id", "created", "modified", "confidence", "links"];

/// A scalar (or flat list) value of the frontmatter YAML subset.
#[derive(Debug, Clone, PartialEq)]
enum Yaml {
    /// Single scalar, kept as its trimmed source text (quotes stripped).
    Scalar(String),
    /// Flat list of string items (inline `[a, b]` or block `- a`).
    List(Vec<String>),
}

impl Yaml {
    fn as_str(&self) -> Option<&str> {
        match self {
            Yaml::Scalar(s) if !s.is_empty() => Some(s),
            _ => None,
        }
    }

    fn as_json(&self) -> JsonValue {
        match self {
            Yaml::Scalar(raw) => parse_scalar_json(raw),
            Yaml::List(items) => JsonValue::Array(
                items
                    .iter()
                    .map(|item| JsonValue::String(item.clone()))
                    .collect(),
            ),
        }
    }
}

/// Convert one AMP node file (Markdown text) into v2 interchange lines.
pub fn convert_str(source: &str) -> Result<Conversion> {
    let (frontmatter, body) = split_frontmatter(source);
    let (fields, unparsed) = match frontmatter.as_deref() {
        Some(raw) => parse_frontmatter(raw),
        None => (BTreeMap::new(), Vec::new()),
    };

    let mut stats = ConversionStats::default();
    let body = body.trim().to_string();
    if body.is_empty() {
        stats.skipped += 1;
        return Ok(Conversion {
            lines: Vec::new(),
            stats,
        });
    }

    let id = fields.get("id").and_then(Yaml::as_str).map(str::to_string);
    let scope = fields.get("scope").and_then(Yaml::as_str);
    let namespace = scoped_namespace("amp", scope);
    let key = match &id {
        Some(id) => id.clone(),
        None => content_key("amp", &namespace, &body),
    };
    let created_at_ms = fields.get("created").and_then(yaml_timestamp).unwrap_or(0);
    let updated_at_ms = fields
        .get("modified")
        .and_then(yaml_timestamp)
        .unwrap_or(created_at_ms);

    let mut line = base_line(namespace, key, body.clone(), created_at_ms, updated_at_ms);
    line.metadata
        .insert("source".to_string(), Value::String("amp".to_string()));
    if let Some(id) = &id {
        line.metadata
            .insert("source_id".to_string(), Value::String(id.clone()));
    }

    // Confidence has a v2 destination only when it is a valid [0,1] number;
    // the transport rejects the rest, so out-of-range values stay as metadata.
    if let Some(raw) = fields.get("confidence") {
        let parsed = match raw {
            Yaml::Scalar(s) => s.parse::<f64>().ok(),
            Yaml::List(_) => None,
        };
        match parsed {
            Some(n) if n.is_finite() && (0.0..=1.0).contains(&n) => line.confidence = n as f32,
            _ => {
                stats.discard("amp.confidence_out_of_range");
                insert_meta(&mut line.metadata, "amp.confidence", &raw.as_json());
            }
        }
    }

    // Links: body wiki-links first (in appearance order), then frontmatter
    // `links` entries that were not already mentioned.
    let mut links: Vec<String> = wiki_links(&body);
    if let Some(Yaml::List(items)) = fields.get("links") {
        for item in items {
            if !links.contains(item) {
                links.push(item.clone());
            }
        }
    }
    if !links.is_empty() {
        line.metadata
            .insert("amp.links".to_string(), Value::ListString(links));
    }

    for (field, raw) in &fields {
        if CONSUMED.contains(&field.as_str()) {
            continue;
        }
        insert_meta(&mut line.metadata, &format!("amp.{field}"), &raw.as_json());
    }
    if !unparsed.is_empty() {
        line.metadata.insert(
            "amp.frontmatter_raw".to_string(),
            Value::String(unparsed.join("\n")),
        );
    }

    stats.converted += 1;
    Ok(Conversion {
        lines: vec![line],
        stats,
    })
}

/// Convert one AMP node file into v2 interchange lines.
pub fn convert_file(path: impl AsRef<Path>) -> Result<Conversion> {
    convert_str(&read_source_file(path.as_ref())?)
}

fn yaml_timestamp(raw: &Yaml) -> Option<u64> {
    timestamp_ms(&raw.as_json())
}

fn parse_scalar_json(raw: &str) -> JsonValue {
    match raw {
        "true" => JsonValue::Bool(true),
        "false" => JsonValue::Bool(false),
        "null" | "~" => JsonValue::Null,
        _ => {
            if let Ok(i) = raw.parse::<i64>() {
                JsonValue::Number(i.into())
            } else if let Ok(f) = raw.parse::<f64>() {
                serde_json::Number::from_f64(f)
                    .map(JsonValue::Number)
                    .unwrap_or_else(|| JsonValue::String(raw.to_string()))
            } else {
                JsonValue::String(raw.to_string())
            }
        }
    }
}

/// Split an optional leading `---` frontmatter block from the Markdown body.
/// CRLF is normalized first (a Windows editor saves `\r\n`).
fn split_frontmatter(source: &str) -> (Option<String>, String) {
    let normalized = source.replace("\r\n", "\n");
    let Some(rest) = normalized.strip_prefix("---\n") else {
        return (None, normalized);
    };
    // Empty frontmatter block (`---\n---\n`).
    if let Some(after) = rest.strip_prefix("---\n") {
        return (Some(String::new()), after.to_string());
    }
    // Closing delimiter is a line that is exactly `---` (tolerate EOF).
    let close = rest.find("\n---\n").map(|i| (i, i + 5)).or_else(|| {
        rest.strip_suffix("\n---")
            .map(|head| (head.len(), rest.len()))
    });
    let Some((end, after_start)) = close else {
        return (None, normalized);
    };
    let frontmatter = rest[..end].to_string();
    let body = rest[after_start..].to_string();
    (Some(frontmatter), body)
}

/// Parse the YAML subset AMP frontmatter uses: `key: scalar`, `key: [a, b]`
/// and `key:` + `- item` blocks. Anything more complex (nested maps, object
/// lists) is returned verbatim in `unparsed` so it is preserved, never lost.
fn parse_frontmatter(raw: &str) -> (BTreeMap<String, Yaml>, Vec<String>) {
    let mut fields = BTreeMap::new();
    let mut unparsed = Vec::new();
    let lines: Vec<&str> = raw.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            i += 1;
            continue;
        }
        let indented = line.starts_with(' ') || line.starts_with('\t');
        let Some((key, rest)) = trimmed.split_once(':') else {
            unparsed.push(line.to_string());
            i += 1;
            continue;
        };
        if indented {
            // Orphan indented line: belongs to a block we could not parse.
            unparsed.push(line.to_string());
            i += 1;
            continue;
        }
        let key = key.trim().to_string();
        let value = rest.trim();
        if !value.is_empty() {
            fields.insert(key, parse_yaml_value(value));
            i += 1;
            continue;
        }
        // Empty value: collect the indented block that follows (if any).
        let mut block: Vec<&str> = Vec::new();
        let mut j = i + 1;
        while j < lines.len()
            && (lines[j].starts_with(' ')
                || lines[j].starts_with('\t')
                || lines[j].trim().is_empty())
        {
            block.push(lines[j]);
            j += 1;
        }
        let items: Vec<&str> = block
            .iter()
            .filter(|l| !l.trim().is_empty())
            .map(|l| l.trim())
            .collect();
        if items.is_empty() {
            fields.insert(key, Yaml::Scalar(String::new()));
        } else if items.iter().all(|item| item.starts_with("- ")) {
            fields.insert(
                key,
                Yaml::List(
                    items
                        .iter()
                        .filter_map(|item| item.strip_prefix("- "))
                        .map(unquote)
                        .collect(),
                ),
            );
        } else {
            unparsed.push(format!("{key}:"));
            unparsed.extend(block.iter().map(|l| l.to_string()));
        }
        i = j;
    }
    (fields, unparsed)
}

fn parse_yaml_value(value: &str) -> Yaml {
    if let Some(inner) = value.strip_prefix('[').and_then(|v| v.strip_suffix(']')) {
        return Yaml::List(
            inner
                .split(',')
                .map(str::trim)
                .filter(|item| !item.is_empty())
                .map(unquote)
                .collect(),
        );
    }
    Yaml::Scalar(unquote(value))
}

fn unquote(raw: &str) -> String {
    let trimmed = raw.trim();
    let unquoted = trimmed
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .or_else(|| {
            trimmed
                .strip_prefix('\'')
                .and_then(|s| s.strip_suffix('\''))
        });
    unquoted.unwrap_or(trimmed).to_string()
}

/// `[[target]]` occurrences in order of first appearance.
fn wiki_links(body: &str) -> Vec<String> {
    let mut links = Vec::new();
    let mut rest = body;
    while let Some(start) = rest.find("[[") {
        let after = &rest[start + 2..];
        let Some(end) = after.find("]]") else {
            break;
        };
        let target = after[..end].trim();
        if !target.is_empty() && !target.contains('\n') && !links.iter().any(|l| l == target) {
            links.push(target.to_string());
        }
        rest = &after[end + 2..];
    }
    links
}
