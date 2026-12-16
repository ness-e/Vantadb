//! AGENTS.md → VantaDB importer.
//!
//! [AGENTS.md](https://agents.md/) is plain Markdown with no required fields:
//! instructions for coding agents (build steps, conventions, gotchas). It has
//! no memory schema, so this importer mirrors the Markdown lane
//! (`vanta_memory::seed::md_import`): the document is split into
//! heading-delimited sections and each section becomes one memory record, so
//! retrieval returns the relevant instruction instead of the whole file.
//!
//! Section keys are slugs of the heading breadcrumb (`top/child` → `top-child`),
//! disambiguated with a numeric suffix when a heading repeats. Fenced code
//! blocks are payload, never structure: a `# comment` inside a fence is not a
//! heading.
//!
//! Mapping table and declared limits: `docs/api/MEMORY_INTERCHANGE_FORMAT.md`.

use std::collections::BTreeMap;
use std::path::Path;

use super::{base_line, read_source_file, Conversion, ConversionStats};
use crate::error::Result;
use crate::sdk::types::Value;

/// Namespace every AGENTS.md record lands in (the format carries no scope).
const NAMESPACE: &str = "agents-md";

/// Longest section slug kept verbatim; keys are capped at 512 bytes by the
/// transport, and heading text is unbounded.
const MAX_KEY_BYTES: usize = 400;

/// Convert one AGENTS.md document (Markdown text) into v2 interchange lines.
pub fn convert_str(source: &str) -> Result<Conversion> {
    let mut stats = ConversionStats::default();
    let mut lines = Vec::new();
    let mut seen_keys: BTreeMap<String, u32> = BTreeMap::new();
    // Open heading path: (level, heading text), popped by level.
    let mut path: Vec<(usize, String)> = Vec::new();

    for section in split_sections(source) {
        if let Some(heading) = &section.heading {
            while matches!(path.last(), Some((level, _)) if *level >= section.level) {
                path.pop();
            }
            path.push((section.level, heading.clone()));
        }
        let breadcrumb = path
            .iter()
            .map(|(_, heading)| heading.as_str())
            .collect::<Vec<_>>()
            .join(" / ");

        // The heading alone is structure, not memory: only a section with a
        // body is imported (a heading-only section is counted).
        let has_body = match &section.heading {
            Some(_) => section
                .lines
                .get(1..)
                .is_some_and(|rest| rest.iter().any(|line| !line.trim().is_empty())),
            None => section.lines.iter().any(|line| !line.trim().is_empty()),
        };
        if !has_body {
            if section.heading.is_some() {
                stats.discard("section.empty");
            }
            continue;
        }

        let base = if breadcrumb.is_empty() {
            "preamble".to_string()
        } else {
            bounded(slug(&breadcrumb))
        };
        let count = seen_keys.entry(base.clone()).or_insert(0);
        *count += 1;
        let key = if *count == 1 {
            base
        } else {
            format!("{base}-{count}")
        };

        let payload = section.lines.join("\n").trim().to_string();
        let mut line = base_line(NAMESPACE.to_string(), key, payload, 0, 0);
        if section.heading.is_some() {
            line.metadata
                .insert("agents_md.heading".to_string(), Value::String(breadcrumb));
            line.metadata.insert(
                "agents_md.level".to_string(),
                Value::Int(section.level as i64),
            );
        }
        line.metadata.insert(
            "agents_md.section".to_string(),
            Value::Int(lines.len() as i64),
        );
        lines.push(line);
        stats.converted += 1;
    }

    Ok(Conversion { lines, stats })
}

/// Convert an AGENTS.md file into v2 interchange lines.
pub fn convert_file(path: impl AsRef<Path>) -> Result<Conversion> {
    convert_str(&read_source_file(path.as_ref())?)
}

struct Section {
    heading: Option<String>,
    level: usize,
    lines: Vec<String>,
}

/// Split Markdown into heading-delimited sections, keeping every line in
/// exactly one section (preamble included, with `heading: None`). Fence-aware:
/// headings inside ``` / ~~~ blocks are content.
fn split_sections(md: &str) -> Vec<Section> {
    let normalized = md.replace("\r\n", "\n");
    let mut sections = Vec::new();
    let mut current = Section {
        heading: None,
        level: 0,
        lines: Vec::new(),
    };
    let mut fence: Option<&str> = None;
    for line in normalized.lines() {
        let trimmed = line.trim_start();
        if let Some(marker) = fence {
            if trimmed.starts_with(marker) {
                fence = None;
            }
            current.lines.push(line.to_string());
            continue;
        }
        if let Some(marker) = fence_marker(trimmed) {
            fence = Some(marker);
            current.lines.push(line.to_string());
            continue;
        }
        if let Some((level, heading)) = atx_heading(line) {
            if !current.lines.is_empty() {
                sections.push(current);
            }
            current = Section {
                heading: Some(heading),
                level,
                lines: vec![line.to_string()],
            };
            continue;
        }
        current.lines.push(line.to_string());
    }
    if !current.lines.is_empty() {
        sections.push(current);
    }
    sections
}

fn fence_marker(trimmed: &str) -> Option<&'static str> {
    ["```", "~~~"]
        .into_iter()
        .find(|marker| trimmed.starts_with(marker))
}

/// Parse an ATX heading (`#`..`######` + space + text). Returns the level and
/// the heading text (closing hashes stripped).
fn atx_heading(line: &str) -> Option<(usize, String)> {
    let trimmed = line.trim_end();
    let hashes = trimmed.chars().take_while(|c| *c == '#').count();
    if hashes == 0 || hashes > 6 {
        return None;
    }
    let rest = &trimmed[hashes..];
    if rest.is_empty() {
        return Some((hashes, String::new()));
    }
    if !rest.starts_with(' ') && !rest.starts_with('\t') {
        return None; // `#hashtag` is not a heading
    }
    Some((hashes, rest.trim().trim_end_matches('#').trim().to_string()))
}

/// Lowercase alphanumeric runs joined by `-` (namespace-friendly slug).
fn slug(text: &str) -> String {
    let mut out = String::new();
    let mut pending_dash = false;
    for c in text.chars() {
        if c.is_alphanumeric() {
            if pending_dash && !out.is_empty() {
                out.push('-');
            }
            pending_dash = false;
            out.extend(c.to_lowercase());
        } else {
            pending_dash = true;
        }
    }
    if out.is_empty() {
        "section".to_string()
    } else {
        out
    }
}

fn bounded(mut key: String) -> String {
    while key.len() > MAX_KEY_BYTES {
        key.pop();
    }
    key
}
