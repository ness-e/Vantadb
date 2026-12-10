//! Optional SCIP import (FIND-1090): compiler-grade resolution as edge evidence.
//!
//! The heuristic passes of [`crate::index_repo`] resolve by name
//! (`references` 0.5, `calls` 0.8): they never know a type, so they cannot
//! claim the exactness a compiler or language server has. SCIP (the
//! Sourcegraph Code Intelligence Protocol, `scip.proto`) is the portable
//! output of those indexers (rust-analyzer, scip-python, scip-typescript, …):
//! every definition and reference is a moniker plus a source range, already
//! resolved semantically.
//!
//! This module imports an `index.scip` **offline, after** `index_repo`:
//!
//! - a definition occurrence maps its moniker to the innermost indexed symbol
//!   whose span contains the occurrence range;
//! - a reference occurrence maps its range the same way, and its moniker to the
//!   symbol its definition mapped;
//! - both sides resolved uniquely → one `references` edge at weight 1.0 with
//!   [`EvidenceOrigin::Unknown`] / `strategy = "scip"` evidence. Anything
//!   ambiguous or unmatched creates nothing: the import never guesses.
//!
//! It never runs in the write path, and the input is optional: without an
//! `index.scip` the namespace is left untouched. The SCIP `project_root` must
//! be the root the namespace was indexed with (`Document.relative_path` is
//! matched as-is against the file records): a different root matches nothing
//! and therefore adds no edge.
//!
//! Declared limits:
//! - `EvidenceOrigin` has no `Scip` variant yet (it is `#[non_exhaustive]` in
//!   the core SDK): the provenance is carried by `strategy = "scip"` and the
//!   origin reads `Unknown` until the core adds the variant.
//! - A re-index of a file drops its edges (the symbol owns them), so the SCIP
//!   upgrade of that file is gone until the import runs again: run the import
//!   as the LAST step after indexing.
//! - A SCIP pair that disappears from a later index leaves its edge behind
//!   until the file is re-indexed (the edge is then rebuilt heuristically).
//! - The decoded `Index` lives in memory (every moniker and range of the whole
//!   index): a SCIP index of a very large repo is correspondingly large. The
//!   bytes are streamed from the file (`parse_from_reader`), never duplicated.
//!   It is an offline step, never the write path, and the caller decides when
//!   to run it.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use protobuf::Message;
use scip::types::occurrence::Typed_range;
use scip::types::{Index, Occurrence, SymbolRole};
use serde::Serialize;
use vantadb::sdk::MemoryFilterItem;
use vantadb::sdk::{
    EdgeEvidence, Embedded, EvidenceOrigin, EvidenceSpan, FilterOp, MemoryListOptions, Value,
};

use crate::{IndexError, CHUNKER_VERSION, EDGE_REFERENCES, KEY_SYMBOL_PREFIX};

/// Environment variable a host reads to locate the optional SCIP index.
pub const SCIP_INDEX_ENV: &str = "VANTADB_SCIP_INDEX";

/// Weight of a SCIP-resolved edge: compiler-grade resolution, the only
/// producer allowed to declare full confidence (see [`crate::CALL_CONFIDENCE`]).
pub const SCIP_CONFIDENCE: f32 = 1.0;

/// Evidence strategy of a SCIP-resolved edge ([`EdgeEvidence::strategy`] is
/// producer-defined; `scip` is the vocabulary the core documents).
const SCIP_STRATEGY: &str = "scip";

/// Producer identity recorded in the evidence: same `name/version` shape as
/// the other producers of the crate. The version is the chunker generation
/// because the span mapping is only valid against the spans it produced.
fn scip_producer() -> String {
    format!("vantadb-code/{CHUNKER_VERSION}")
}

/// Outcome of one SCIP import.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ScipImportReport {
    /// SCIP documents whose path matched an indexed file.
    pub documents: usize,
    /// Definition occurrences mapped to exactly one indexed symbol.
    pub definitions: usize,
    /// Reference occurrences resolved to a unique source/target pair.
    pub references: usize,
    /// Distinct edges written or upgraded to [`SCIP_CONFIDENCE`].
    pub edges: usize,
    /// Occurrences left alone because a side did not map uniquely.
    pub unmatched: usize,
}

/// Import the SCIP index named by [`SCIP_INDEX_ENV`], if the variable is set.
///
/// Thin environment glue over [`import_scip`]: hosts that do not want to plumb
/// a path can honor the variable, and nothing happens when it is unset.
pub fn import_scip_from_env(
    embedded: &Embedded,
    namespace: &str,
) -> Result<ScipImportReport, IndexError> {
    match std::env::var_os(SCIP_INDEX_ENV) {
        Some(path) => import_scip(embedded, namespace, Some(Path::new(&path))),
        None => Ok(ScipImportReport::default()),
    }
}

/// Import an `index.scip` into an already-indexed namespace.
///
/// `scip_path` is optional (`None` = no SCIP step) and a path that does not
/// exist is a no-op too: the import is never a mandatory step. Only a file that
/// exists but cannot be read or decoded is an error
/// ([`IndexError::Path`]).
///
/// Idempotent: a pair already at [`SCIP_CONFIDENCE`] is not rewritten (only its
/// evidence is upserted); a heuristic edge of the same pair is replaced, never
/// shadowed (`add_edge` does not deduplicate).
pub fn import_scip(
    embedded: &Embedded,
    namespace: &str,
    scip_path: Option<&Path>,
) -> Result<ScipImportReport, IndexError> {
    let Some(scip_path) = scip_path else {
        return Ok(ScipImportReport::default());
    };
    if !scip_path.is_file() {
        return Ok(ScipImportReport::default());
    }
    let file = std::fs::File::open(scip_path).map_err(|error| {
        IndexError::Path(format!("cannot read SCIP index {scip_path:?}: {error}"))
    })?;
    // Streamed from the file: no second full copy of the index bytes in memory
    // (the parsed `Index` itself is the remaining, unavoidable footprint).
    let index = Index::parse_from_reader(&mut std::io::BufReader::new(file))
        .map_err(|error| IndexError::Path(format!("{scip_path:?} is not a SCIP index: {error}")))?;
    import_index(embedded, namespace, &index)
}

/// Import a decoded index: map, resolve and write.
fn import_index(
    embedded: &Embedded,
    namespace: &str,
    index: &Index,
) -> Result<ScipImportReport, IndexError> {
    let symbols = load_symbol_spans(embedded, namespace)?;
    let mut report = ScipImportReport::default();
    let definitions = resolve_definitions(index, &symbols, &mut report);
    let pairs = resolve_references(index, &symbols, &definitions, &mut report);
    report.edges = write_scip_edges(embedded, &pairs)?;
    Ok(report)
}

// ── Symbol spans ───────────────────────────────────────────────────────────

/// Span of one indexed symbol record (1-based lines, inclusive, as stored in
/// its metadata by `index_repo`).
#[derive(Debug, Clone, Copy)]
struct SymbolSpan {
    id: u128,
    start_line: u64,
    end_line: u64,
}

/// Every symbol record of the namespace, grouped by repo-relative path.
///
/// Payload text is dropped with each page: only the id and the stored span are
/// kept (same memory discipline as the name index of `index_repo`).
fn load_symbol_spans(
    embedded: &Embedded,
    namespace: &str,
) -> Result<HashMap<String, Vec<SymbolSpan>>, IndexError> {
    const PAGE: usize = 500;
    let mut spans: HashMap<String, Vec<SymbolSpan>> = HashMap::new();
    let mut cursor: Option<usize> = None;
    loop {
        let page = embedded
            .list(
                namespace,
                MemoryListOptions {
                    filter_ops: Some(vec![MemoryFilterItem {
                        field: "kind".into(),
                        op: FilterOp::Eq,
                        value: Value::String("symbol".into()),
                    }]),
                    limit: PAGE,
                    cursor,
                    include_quarantined: true,
                    ..Default::default()
                },
            )
            .map_err(IndexError::Engine)?;
        for record in page.records {
            if !record.key.starts_with(KEY_SYMBOL_PREFIX) {
                continue;
            }
            let Some(path) = crate::metadata_str(&record.metadata, "path") else {
                continue;
            };
            let (Some(Value::Int(start)), Some(Value::Int(end))) = (
                record.metadata.get("line_start"),
                record.metadata.get("line_end"),
            ) else {
                continue;
            };
            if *start < 0 || *end < *start {
                continue;
            }
            spans.entry(path).or_default().push(SymbolSpan {
                id: record.node_id,
                start_line: *start as u64,
                end_line: *end as u64,
            });
        }
        cursor = page.next_cursor;
        if cursor.is_none() {
            break;
        }
    }
    Ok(spans)
}

/// The innermost symbol whose span contains `[start_line, end_line]`.
///
/// `None` when nothing contains it or two symbols tie for innermost: an
/// ambiguous range maps to nothing, never to an arbitrary pick.
fn innermost_containing(spans: &[SymbolSpan], start_line: u64, end_line: u64) -> Option<u128> {
    let mut best: Option<(u64, u128)> = None;
    let mut tied = false;
    for span in spans {
        if span.start_line > start_line || span.end_line < end_line {
            continue;
        }
        let size = span.end_line - span.start_line;
        match best {
            Some((best_size, _)) if best_size < size => {}
            Some((best_size, _)) if best_size == size => tied = true,
            _ => {
                best = Some((size, span.id));
                tied = false;
            }
        }
    }
    match best {
        Some((_, id)) if !tied => Some(id),
        _ => None,
    }
}

// ── Occurrence spans ──────────────────────────────────────────────────────

/// 1-based inclusive line span covered by an occurrence.
///
/// The typed range takes precedence over the deprecated `range`
/// (`scip.proto`); a typed encoding this version does not know is NOT
/// misread as the legacy one (`Typed_range` is `non_exhaustive`).
#[allow(deprecated)] // `range` is deprecated by scip.proto; real indexers still emit it.
fn occurrence_span(occurrence: &Occurrence) -> Option<(u64, u64)> {
    match &occurrence.typed_range {
        Some(Typed_range::SingleLineRange(range)) => {
            let line = u64::try_from(range.line).ok()?;
            Some((line + 1, line + 1))
        }
        Some(Typed_range::MultiLineRange(range)) => {
            let start = u64::try_from(range.start_line).ok()?;
            let end = u64::try_from(range.end_line).ok()?;
            if end < start || range.end_character < 0 {
                return None; // malformed: no match is better than a made-up one
            }
            Some((
                start + 1,
                half_open_end_line(start, end, range.end_character),
            ))
        }
        Some(_) => None,
        None => match occurrence.range.as_slice() {
            // [line, start_char, end_char]: one line.
            [line, _, _] => {
                let line = u64::try_from(*line).ok()?;
                Some((line + 1, line + 1))
            }
            // [start_line, start_char, end_line, end_char].
            [start_line, _, end_line, end_char] => {
                let start = u64::try_from(*start_line).ok()?;
                let end = u64::try_from(*end_line).ok()?;
                if end < start || *end_char < 0 {
                    return None;
                }
                Some((start + 1, half_open_end_line(start, end, *end_char)))
            }
            _ => None,
        },
    }
}

/// Last 1-based line covered by a half-open 0-based `[start, end)` range: an
/// end at column 0 of a later line does not cover that line.
fn half_open_end_line(start_line: u64, end_line: u64, end_character: i32) -> u64 {
    let last = if end_character == 0 && end_line > start_line {
        end_line
    } else {
        end_line + 1
    };
    last.max(start_line + 1)
}

/// Whether the occurrence declares a definition (`SymbolRole::Definition` bit).
/// Per `scip.proto`, an occurrence without that bit is a reference.
fn is_definition(occurrence: &Occurrence) -> bool {
    occurrence.symbol_roles & SymbolRole::Definition as i32 != 0
}

// ── Moniker resolution ────────────────────────────────────────────────────

/// Identity of a definition in the moniker map.
///
/// Local monikers are document-scoped (`scip.proto`: "Local symbols MUST only
/// be used for entities which are local to a Document"), so the document is
/// part of their identity. A global moniker is unique on its own.
fn definition_key(document: &str, symbol: &str) -> String {
    if symbol.starts_with("local ") {
        format!("{document}\u{0}{symbol}")
    } else {
        symbol.to_string()
    }
}

/// Moniker → the indexed symbol its definition occurrence falls in.
///
/// A moniker defined at two different symbols is stored as `None` (ambiguous)
/// and never resolves: the import does not pick a winner.
fn resolve_definitions(
    index: &Index,
    symbols: &HashMap<String, Vec<SymbolSpan>>,
    report: &mut ScipImportReport,
) -> HashMap<String, Option<u128>> {
    let mut definitions: HashMap<String, Option<u128>> = HashMap::new();
    for document in &index.documents {
        let Some(spans) = symbols.get(&document.relative_path) else {
            continue;
        };
        report.documents += 1;
        for occurrence in &document.occurrences {
            if occurrence.symbol.is_empty() || !is_definition(occurrence) {
                continue;
            }
            let key = definition_key(&document.relative_path, &occurrence.symbol);
            let mapped = occurrence_span(occurrence)
                .and_then(|(start, end)| innermost_containing(spans, start, end));
            let Some(id) = mapped else {
                // A definition we cannot place conflicts with any mapped one:
                // the moniker becomes ambiguous instead of resolving to the
                // placeable definition (never guess).
                definitions.insert(key, None);
                report.unmatched += 1;
                continue;
            };
            report.definitions += 1;
            match definitions.get_mut(&key) {
                Some(existing) if *existing != Some(id) => *existing = None,
                Some(_) => {}
                None => {
                    definitions.insert(key, Some(id));
                }
            }
        }
    }
    definitions
}

/// One edge per `(source, target)` pair, with the occurrence span that
/// resolved it (first occurrence wins: deterministic `BTreeMap` order).
fn resolve_references(
    index: &Index,
    symbols: &HashMap<String, Vec<SymbolSpan>>,
    definitions: &HashMap<String, Option<u128>>,
    report: &mut ScipImportReport,
) -> BTreeMap<(u128, u128), (u64, u64)> {
    let mut pairs = BTreeMap::new();
    for document in &index.documents {
        let Some(spans) = symbols.get(&document.relative_path) else {
            continue;
        };
        for occurrence in &document.occurrences {
            if occurrence.symbol.is_empty() || is_definition(occurrence) {
                continue;
            }
            let Some((start, end)) = occurrence_span(occurrence) else {
                report.unmatched += 1;
                continue;
            };
            let Some(source) = innermost_containing(spans, start, end) else {
                report.unmatched += 1;
                continue;
            };
            let key = definition_key(&document.relative_path, &occurrence.symbol);
            let Some(target) = definitions.get(&key).copied().flatten() else {
                report.unmatched += 1;
                continue;
            };
            if source == target {
                continue; // a symbol referencing itself: no edge to add
            }
            report.references += 1;
            pairs.entry((source, target)).or_insert((start, end));
        }
    }
    pairs
}

// ── Writing ───────────────────────────────────────────────────────────────

/// Write (or upgrade) the resolved pairs and attach their SCIP evidence.
/// Returns the number of edges written at [`SCIP_CONFIDENCE`].
fn write_scip_edges(
    embedded: &Embedded,
    pairs: &BTreeMap<(u128, u128), (u64, u64)>,
) -> Result<usize, IndexError> {
    let mut by_source: BTreeMap<u128, BTreeMap<u128, (u64, u64)>> = BTreeMap::new();
    for ((source, target), span) in pairs {
        by_source.entry(*source).or_default().insert(*target, *span);
    }
    let mut written = 0usize;
    for (source, targets) in by_source {
        let existing = forward_reference_weights(embedded, source)?;
        for (target, (start, end)) in targets {
            let already_full = existing
                .get(&target)
                .is_some_and(|weights| weights.contains(&SCIP_CONFIDENCE));
            if !already_full {
                if existing.contains_key(&target) {
                    // `add_edge` appends and never deduplicates: the heuristic
                    // edge is replaced, not shadowed (FIND-1026's defect D2).
                    embedded
                        .remove_edge(source, target, EDGE_REFERENCES)
                        .map_err(IndexError::Engine)?;
                }
                embedded
                    .add_edge(source, target, EDGE_REFERENCES, Some(SCIP_CONFIDENCE), None)
                    .map_err(IndexError::Engine)?;
                written += 1;
            }
            embedded
                .put_edge_evidence(source, target, EDGE_REFERENCES, scip_evidence(start, end))
                .map_err(IndexError::Engine)?;
        }
    }
    Ok(written)
}

/// Forward `references` edge weights of a node, by target.
fn forward_reference_weights(
    embedded: &Embedded,
    source: u128,
) -> Result<HashMap<u128, Vec<f32>>, IndexError> {
    let Some(node) = embedded.get_node(source)? else {
        return Ok(HashMap::new());
    };
    let mut weights: HashMap<u128, Vec<f32>> = HashMap::new();
    for edge in &node.edges {
        if edge.reverse || edge.label != EDGE_REFERENCES {
            continue;
        }
        weights.entry(edge.target).or_default().push(edge.weight);
    }
    Ok(weights)
}

/// Evidence of a SCIP-resolved edge: exact semantic resolution.
fn scip_evidence(start_line: u64, end_line: u64) -> EdgeEvidence {
    EdgeEvidence {
        // `EvidenceOrigin` has no `Scip` variant yet (it is `#[non_exhaustive]`
        // in the core SDK): `Unknown` is the honest "not declared" origin and
        // the strategy carries the provenance.
        origin: EvidenceOrigin::Unknown,
        strategy: Some(SCIP_STRATEGY.into()),
        confidence: Some(SCIP_CONFIDENCE),
        reported_weight: Some(SCIP_CONFIDENCE),
        span: Some(EvidenceSpan {
            start_line,
            end_line,
        }),
        producer: Some(scip_producer()),
        ..Default::default()
    }
}

#[cfg(test)]
#[path = "scip_import_tests.rs"]
mod tests;
