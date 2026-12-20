//! Document ingestors (MEMG-08 / MGR-25): format → chunks [`MemoryInput`].
//!
//! Each [`Ingestor`] maps one source file to memory chunks that carry
//! **mandatory provenance** in `metadata`:
//!
//! | key | value |
//! |-----|-------|
//! | `source` | origin file path, relative to the scan root (forward slashes) |
//! | `page`   | page number — `0` for formats without pagination (txt/json/csv) |
//! | `chunk`  | 0-based chunk index within the file |
//!
//! The keys are flat by design: the memory `Value` type has no object variant,
//! and nested metadata objects are rejected at the MCP boundary. The shape
//! mirrors the MGR-25 provenance precedent already used in-repo
//! (`examples/rag_pdf_chat/rag_pdf_demo.py`).
//!
//! [`scan_ingestable_sources`] walks a directory (shared traversal guard from
//! [`super::sources`]), dispatches each file to the ingestor that declares its
//! extension, and enforces [`SOURCE_CHAR_BUDGET`] over the **emitted payload**
//! (chunk overlap included): the chunk that crosses the budget is truncated to
//! fit and the scan stops — declared truncation (plan pre-mortem 3).
//!
//! Declared format order (cost/benefit, plan Task 52): **txt/json/csv/md**
//! (this module) → **html** (this module, native tag stripper) → **docx**
//! (`zip` + `quick-xml`) → **pdf** (`pdf-extract`; host only, not compiled for
//! wasm32). Source-code files (rs/py/ts) are out of scope by MGR-22 — they
//! belong to the code graph, not to document ingestion.
//!
//! Binary formats receive bytes through [`Ingestor::ingest_bytes`]
//! (`FIND-1108`): the default decodes UTF-8 and delegates to
//! [`Ingestor::ingest`], so text formats keep exactly one path.

use std::path::Path;

use crate::error::{Error, Result};
use crate::sdk::types::{MemoryInput, Value};
use crate::wiki::chunker::{chunk_text, DEFAULT_OVERLAP_CHARS, DEFAULT_TARGET_CHARS};
use crate::wiki::sources::{collect_text_files, SOURCE_CHAR_BUDGET};

/// Provenance metadata key: origin file path, relative to the scan root
/// (forward-slash separated, stable across OS).
pub const META_SOURCE: &str = "source";
/// Provenance metadata key: page number (`0` for formats without pagination;
/// [`PdfIngestor`] emits the real 1-based page number).
pub const META_PAGE: &str = "page";
/// Provenance metadata key: 0-based chunk index within the file.
pub const META_CHUNK: &str = "chunk";

/// A format ingestor: maps one source file to memory chunks.
///
/// Implementors declare the file extensions they handle and (optionally)
/// override [`Ingestor::ingest`] when the format is not already plain text
/// (html strips markup) or [`Ingestor::ingest_bytes`] when it is binary
/// (docx, pdf).
pub trait Ingestor: Send + Sync {
    /// Lowercase file extensions handled by this ingestor (no leading dot).
    /// Matching is **exact-case**: a `NOTES.TXT` file is not matched by `txt`.
    fn extensions(&self) -> &'static [&'static str];

    /// Format → chunks. The provided implementation chunks the raw text with
    /// the wiki chunker (target [`DEFAULT_TARGET_CHARS`], overlap
    /// [`DEFAULT_OVERLAP_CHARS`]) and stamps the mandatory provenance
    /// (`source`/`page`/`chunk`) on every chunk under the deterministic key
    /// `{file}#{chunk}` — a re-scan of the same tree reuses keys, so
    /// re-ingesting updates records instead of duplicating them.
    ///
    /// Note: the write boundary (`Embedded::put`/`put_batch`) rejects keys
    /// longer than 512 bytes — a relative path long enough to push the key
    /// past that limit will make the consuming write fail (the batch is
    /// validated as a whole).
    ///
    /// Errors are per-file: callers of [`scan_ingestable_sources`] skip a
    /// failing source with a trace log, never fail the whole scan.
    fn ingest(&self, namespace: &str, file: &str, content: &str) -> Result<Vec<MemoryInput>> {
        let chunks = chunk_text(content, DEFAULT_TARGET_CHARS, DEFAULT_OVERLAP_CHARS);
        let mut inputs = Vec::with_capacity(chunks.len());
        for (chunk_index, chunk) in chunks.into_iter().enumerate() {
            let mut input = MemoryInput::new(namespace, chunk_key(file, chunk_index), chunk);
            input
                .metadata
                .insert(META_SOURCE.to_string(), Value::String(file.to_string()));
            input.metadata.insert(META_PAGE.to_string(), Value::Int(0));
            input
                .metadata
                .insert(META_CHUNK.to_string(), Value::Int(chunk_index as i64));
            inputs.push(input);
        }
        Ok(inputs)
    }

    /// Bytes → chunks (`FIND-1108`). Binary formats ([`DocxIngestor`],
    /// [`PdfIngestor`]) override this; the default decodes UTF-8 and delegates
    /// to [`Ingestor::ingest`], so text formats keep exactly one path.
    ///
    /// Non-UTF-8 input with a text-only ingestor is a per-file `Err` (the
    /// caller skips it with a trace log), never a panic.
    fn ingest_bytes(&self, namespace: &str, file: &str, bytes: &[u8]) -> Result<Vec<MemoryInput>> {
        match std::str::from_utf8(bytes) {
            Ok(content) => self.ingest(namespace, file, content),
            Err(_) => Err(Error::InvalidInput(format!(
                "ingest: `{file}` is not UTF-8 text and its format has no binary ingestor"
            ))),
        }
    }

    /// Plain-text rendering of one source file, for text-only consumers.
    ///
    /// [`super::sources::scan_local_sources`] returns
    /// [`super::sources::SourceFile`] values, which carry no metadata and feed
    /// the chunker (and an LLM) directly: a format that carries markup must
    /// strip it here instead of paying for it as tokens or as scan budget.
    /// Default: identity — the file is already text. [`HtmlIngestor`] overrides
    /// it with the same bounded, panic-guarded parse as [`Ingestor::ingest`]
    /// (minus the `<title>`, which has nowhere to go without metadata).
    fn render(&self, content: &str) -> String {
        content.to_string()
    }
}

/// Deterministic chunk key: `{file}#{chunk_index}`.
fn chunk_key(file: &str, chunk_index: usize) -> String {
    format!("{file}#{chunk_index}")
}

/// Plain-text ingestor (`.txt`) — direct chunker over the file text.
pub struct TxtIngestor;

/// JSON ingestor (`.json`, `.jsonl`) — structured field-aware extraction (MGR-25):
/// maps top-level scalar and list properties to typed metadata (`Value::String`,
/// `Value::Int`, `Value::Float`, `Value::Bool`, `Value::ListString`, etc.),
/// while preserving canonical indexable text in `payload`.
pub struct JsonIngestor;

/// CSV ingestor (`.csv`) — structured column-aware extraction (MGR-25):
/// parses header columns, infers scalar types per cell, and stamps them
/// onto metadata for each row chunk.
pub struct CsvIngestor;

/// Markdown ingestor (`.md`, `.markdown`) — structured section & code extractor (MGR-25):
/// extracts YAML/JSON frontmatter, hierarchical headings (`h1`..`h3`), and
/// tagged code blocks (`lang`) as filterable metadata.
pub struct MdIngestor;

/// HTML ingestor (`.html`, `.htm`) — strips markup down to plain text and
/// delegates chunking/provenance to [`TxtIngestor`].
///
/// No parser dependency: a linear state machine drops tags, skips
/// `script`/`style` bodies and comments, decodes a small character-reference
/// table (single pass, non-recursive) and keeps the first `<title>` as flat
/// `title` metadata (the same key [`MdIngestor`] stamps from frontmatter).
/// The input is capped at `HTML_MAX_INPUT_CHARS` *before* parsing and the
/// parse runs under `catch_unwind`, so malformed or hostile markup cannot
/// abort the scan: a per-file `Err` is skipped by the caller.
pub struct HtmlIngestor;

/// DOCX ingestor (`.docx`) — reads `word/document.xml` out of the OOXML zip
/// and keeps the text of its paragraphs (`FIND-1108`).
///
/// Pure Rust (`zip` with the deflate codec + `quick-xml`), so it compiles for
/// wasm32 too. Hostile archives are bounded *before* any decompression: every
/// entry's declared uncompressed size is checked against
/// [`DOCX_MAX_ENTRY_BYTES`] and their sum against [`DOCX_MAX_TOTAL_BYTES`]
/// (a zip header can lie, so the read itself is capped with `take` as well).
/// The XML is read as data with no DTD/entity expansion, and the parse runs
/// under `catch_unwind` (a no-op under `panic = "abort"`): a malformed file is
/// a per-file `Err`/empty text, never an aborted scan.
pub struct DocxIngestor;

/// PDF ingestor (`.pdf`) — real page-aware text extraction (`FIND-1108`).
///
/// Backed by `pdf-extract` (MIT, pulls `lopdf`), which is **host only**: the
/// dependency is declared under `cfg(not(target_arch = "wasm32"))` because
/// the wiki module is unconditional in wasm and a pdf parser there would be
/// dead weight (wasm builds simply do not accept `.pdf`). Each page is
/// chunked separately so `metadata.page` is the real 1-based page number
/// (the same convention as `examples/rag_pdf_chat`). The input is capped at
/// [`PDF_MAX_INPUT_BYTES`], the extracted text at [`PDF_MAX_TEXT_CHARS`], and
/// the parse runs under `catch_unwind` (no-op under `panic = "abort"`).
///
/// Declared residual: the input cap bounds what the parser is handed, but
/// `pdf-extract`/`lopdf` decompress streams internally with no size limit of
/// their own, so a small pdf with inflated streams can still exhaust memory
/// before the text cap applies (an OOM is not catchable). The refusal to add
/// a pdf parser that runs in a bounded worker is a design limit, not an
/// oversight: the ingest path is offline and single-file.
#[cfg(not(target_arch = "wasm32"))]
pub struct PdfIngestor;

impl Ingestor for TxtIngestor {
    fn extensions(&self) -> &'static [&'static str] {
        &["txt"]
    }
}

impl Ingestor for JsonIngestor {
    fn extensions(&self) -> &'static [&'static str] {
        &["json", "jsonl"]
    }

    fn ingest(&self, namespace: &str, file: &str, content: &str) -> Result<Vec<MemoryInput>> {
        let trimmed = content.trim();
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }

        // Try single JSON object or array
        if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(trimmed) {
            match parsed {
                serde_json::Value::Object(map) => {
                    let mut input =
                        MemoryInput::new(namespace, chunk_key(file, 0), trimmed.to_string());
                    stamp_provenance(&mut input, file, 0);
                    for (k, v) in &map {
                        if let Some(val) = json_to_sdk_value(v) {
                            input.metadata.insert(k.clone(), val);
                        }
                    }
                    return Ok(vec![input]);
                }
                serde_json::Value::Array(items) => {
                    let mut inputs = Vec::with_capacity(items.len());
                    for (idx, item) in items.into_iter().enumerate() {
                        let payload = serde_json::to_string(&item).unwrap_or_default();
                        let mut input = MemoryInput::new(namespace, chunk_key(file, idx), payload);
                        stamp_provenance(&mut input, file, idx);
                        if let serde_json::Value::Object(map) = item {
                            for (k, v) in map {
                                if let Some(val) = json_to_sdk_value(&v) {
                                    input.metadata.insert(k, val);
                                }
                            }
                        }
                        inputs.push(input);
                    }
                    return Ok(inputs);
                }
                _ => {}
            }
        }

        // Try line-by-line JSONL
        let mut inputs = Vec::new();
        for line in trimmed.lines() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            if let Ok(serde_json::Value::Object(map)) =
                serde_json::from_str::<serde_json::Value>(line)
            {
                let idx = inputs.len();
                let mut input = MemoryInput::new(namespace, chunk_key(file, idx), line.to_string());
                stamp_provenance(&mut input, file, idx);
                for (k, v) in map {
                    if let Some(val) = json_to_sdk_value(&v) {
                        input.metadata.insert(k, val);
                    }
                }
                inputs.push(input);
            }
        }
        if !inputs.is_empty() {
            return Ok(inputs);
        }

        // Fallback to text chunking if not parseable as JSON objects
        TxtIngestor.ingest(namespace, file, content)
    }
}

impl Ingestor for CsvIngestor {
    fn extensions(&self) -> &'static [&'static str] {
        &["csv"]
    }

    fn ingest(&self, namespace: &str, file: &str, content: &str) -> Result<Vec<MemoryInput>> {
        let rows = parse_csv_records(content);
        if rows.is_empty() {
            return Ok(Vec::new());
        }
        let headers = &rows[0];
        let mut inputs = Vec::with_capacity(rows.len().saturating_sub(1));
        for (row_idx, row) in rows.iter().skip(1).enumerate() {
            let mut pairs = Vec::with_capacity(headers.len());
            let mut metadata_entries = Vec::with_capacity(headers.len());
            for (col_idx, header) in headers.iter().enumerate() {
                let cell = row.get(col_idx).map(String::as_str).unwrap_or("");
                pairs.push(format!("{header}: {cell}"));
                let val = parse_csv_value(cell);
                metadata_entries.push((header.clone(), val));
            }
            let payload = pairs.join(", ");
            let mut input = MemoryInput::new(namespace, chunk_key(file, row_idx), payload);
            stamp_provenance(&mut input, file, row_idx);
            for (k, v) in metadata_entries {
                input.metadata.insert(k, v);
            }
            inputs.push(input);
        }
        if inputs.is_empty() {
            return TxtIngestor.ingest(namespace, file, content);
        }
        Ok(inputs)
    }
}

impl Ingestor for MdIngestor {
    fn extensions(&self) -> &'static [&'static str] {
        &["md", "markdown"]
    }

    fn ingest(&self, namespace: &str, file: &str, content: &str) -> Result<Vec<MemoryInput>> {
        let (frontmatter_meta, body) = extract_md_frontmatter(content);
        let (h1, h2, h3, headings) = extract_md_headings(&body);
        let code_langs = extract_md_code_langs(&body);

        let chunks = chunk_text(&body, DEFAULT_TARGET_CHARS, DEFAULT_OVERLAP_CHARS);
        let mut inputs = Vec::with_capacity(chunks.len());
        for (chunk_index, chunk) in chunks.into_iter().enumerate() {
            let mut input =
                MemoryInput::new(namespace, chunk_key(file, chunk_index), chunk.clone());
            stamp_provenance(&mut input, file, chunk_index);

            // Stamp frontmatter metadata
            for (k, v) in &frontmatter_meta {
                input.metadata.insert(k.clone(), v.clone());
            }

            // Stamp headings
            if let Some(h1_val) = &h1 {
                input
                    .metadata
                    .insert("h1".to_string(), Value::String(h1_val.clone()));
            }
            if let Some(h2_val) = &h2 {
                input
                    .metadata
                    .insert("h2".to_string(), Value::String(h2_val.clone()));
            }
            if let Some(h3_val) = &h3 {
                input
                    .metadata
                    .insert("h3".to_string(), Value::String(h3_val.clone()));
            }
            if !headings.is_empty() {
                input
                    .metadata
                    .insert("headings".to_string(), Value::ListString(headings.clone()));
            }

            // Stamp code langs local to this chunk or inherited from document
            let chunk_langs = extract_md_code_langs(&chunk);
            let active_langs = if !chunk_langs.is_empty() {
                chunk_langs
            } else {
                code_langs.clone()
            };
            if let Some(first_lang) = active_langs.first() {
                input
                    .metadata
                    .insert("lang".to_string(), Value::String(first_lang.clone()));
            }
            if !active_langs.is_empty() {
                input
                    .metadata
                    .insert("code_langs".to_string(), Value::ListString(active_langs));
            }

            inputs.push(input);
        }
        Ok(inputs)
    }
}

impl Ingestor for HtmlIngestor {
    fn extensions(&self) -> &'static [&'static str] {
        &["html", "htm"]
    }

    fn ingest(&self, namespace: &str, file: &str, content: &str) -> Result<Vec<MemoryInput>> {
        let Some((raw_text, title)) = parse_html_guarded(content) else {
            return Err(Error::InvalidInput(format!(
                "html ingest: parser panicked on `{file}`"
            )));
        };
        let mut inputs = TxtIngestor.ingest(namespace, file, &normalize_html_text(&raw_text))?;
        if let Some(title) = title.filter(|t| !t.is_empty()) {
            for input in &mut inputs {
                input
                    .metadata
                    .insert("title".to_string(), Value::String(title.clone()));
            }
        }
        Ok(inputs)
    }

    /// FIND-1109: text-only path (no metadata to carry the `<title>`). Same
    /// bound and panic guard as [`Ingestor::ingest`] (a no-op under
    /// `panic = "abort"`): a parser bug skips this file (empty render), it
    /// never aborts the scan.
    fn render(&self, content: &str) -> String {
        match parse_html_guarded(content) {
            Some((raw_text, _title)) => normalize_html_text(&raw_text),
            None => String::new(),
        }
    }
}

/// Cap on any single docx zip entry, in bytes, checked from the central
/// directory *before* decompressing. A real `word/document.xml` for a document
/// worth scanning is orders of magnitude below it (the scan budget is 28k
/// chars of payload); the cap bounds memory, it is not a target.
const DOCX_MAX_ENTRY_BYTES: u64 = 16 * 1024 * 1024;

/// Cap on the sum of every docx zip entry's declared uncompressed size.
const DOCX_MAX_TOTAL_BYTES: u64 = 64 * 1024 * 1024;

/// Cap on the number of docx zip entries: per-entry metadata is cheap but not
/// free, and a real OOXML package has tens of entries.
const DOCX_MAX_ENTRIES: usize = 4096;

/// The one entry a docx body lives in (Office Open XML word processing part).
const DOCX_DOCUMENT_XML: &str = "word/document.xml";

impl Ingestor for DocxIngestor {
    fn extensions(&self) -> &'static [&'static str] {
        &["docx"]
    }

    fn ingest_bytes(&self, namespace: &str, file: &str, bytes: &[u8]) -> Result<Vec<MemoryInput>> {
        // A parser bug on adversarial input is a per-file skip, never an
        // aborted scan (no-op under `panic = "abort"`).
        let text =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| extract_docx_text(bytes)))
                .map_err(|_| {
                Error::InvalidInput(format!("docx ingest: parser panicked on `{file}`"))
            })??;
        self.ingest(namespace, file, &text)
    }
}

/// Zip caps of [`extract_docx_text`], parameterized so the bomb guard is
/// testable with small numbers instead of a 16 MiB fixture.
#[derive(Clone, Copy)]
struct DocxCaps {
    max_entry: u64,
    max_total: u64,
    max_entries: usize,
}

impl DocxCaps {
    const DEFAULT: Self = Self {
        max_entry: DOCX_MAX_ENTRY_BYTES,
        max_total: DOCX_MAX_TOTAL_BYTES,
        max_entries: DOCX_MAX_ENTRIES,
    };
}

/// Paragraph text of `word/document.xml` inside a docx, with the default caps.
fn extract_docx_text(bytes: &[u8]) -> Result<String> {
    extract_docx_text_capped(bytes, DocxCaps::DEFAULT)
}

/// [`extract_docx_text`] with explicit caps.
///
/// Order matters: the central directory is walked with `by_index_raw` (no
/// decompression) and every declared size is checked before the one entry we
/// read is decompressed.
fn extract_docx_text_capped(bytes: &[u8], caps: DocxCaps) -> Result<String> {
    use std::io::Read;

    let bad = |msg: String| Error::InvalidInput(format!("docx ingest: {msg}"));
    // Bounded before the central directory is parsed: entries are per-entry
    // metadata and the archive itself is already in memory.
    if bytes.len() as u64 > caps.max_total {
        return Err(bad(format!(
            "archive is {} bytes, over the {} byte cap",
            bytes.len(),
            caps.max_total
        )));
    }
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes))
        .map_err(|e| bad(format!("not a zip archive: {e}")))?;
    if archive.len() > caps.max_entries {
        return Err(bad(format!(
            "archive has {} entries, over the {} cap",
            archive.len(),
            caps.max_entries
        )));
    }
    let mut total: u64 = 0;
    for index in 0..archive.len() {
        let entry = archive
            .by_index_raw(index)
            .map_err(|e| bad(format!("entry {index} unreadable: {e}")))?;
        let size = entry.size();
        total = total.saturating_add(size);
        if size > caps.max_entry || total > caps.max_total {
            return Err(bad(format!(
                "decompression bomb guard: entry {index} declares {size} bytes \
                 (running total {total}), over the caps {}/{}",
                caps.max_entry, caps.max_total
            )));
        }
    }
    let mut entry = archive
        .by_name(DOCX_DOCUMENT_XML)
        .map_err(|e| bad(format!("missing `{DOCX_DOCUMENT_XML}`: {e}")))?;
    // The declared size was checked above, but a header can lie: cap the read.
    let mut xml = Vec::new();
    entry
        .by_ref()
        .take(caps.max_entry.saturating_add(1))
        .read_to_end(&mut xml)
        .map_err(|e| bad(format!("reading `{DOCX_DOCUMENT_XML}`: {e}")))?;
    if xml.len() as u64 > caps.max_entry {
        return Err(bad(format!(
            "`{DOCX_DOCUMENT_XML}` decompressed past the {} byte cap",
            caps.max_entry
        )));
    }
    Ok(parse_docx_xml(&xml))
}

/// Text of a `word/document.xml`: paragraph breaks on `w:p`, text on `w:t`,
/// tabs/line breaks on `w:tab`/`w:br`.
///
/// Element names match on the *local* name (prefix-insensitive: `w:t` is
/// `t`). XML entity references arrive as separate `GeneralRef` events in
/// quick-xml 0.42; predefined entities and character references are resolved,
/// anything else stays literal. Malformed XML yields the text parsed so far:
/// this is best-effort extraction over an untrusted file, not validation.
fn parse_docx_xml(xml: &[u8]) -> String {
    use quick_xml::events::Event;

    let mut reader = quick_xml::Reader::from_reader(xml);
    reader.config_mut().trim_text(false);
    let mut buf = Vec::new();
    let mut out = String::new();
    let mut in_text = false;
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => match e.local_name().as_ref() {
                "t" => in_text = true,
                "tab" => out.push('\t'),
                "br" => out.push('\n'),
                _ => {}
            },
            Ok(Event::Empty(e)) => match e.local_name().as_ref() {
                "p" => out.push_str("\n\n"),
                "tab" => out.push('\t'),
                "br" => out.push('\n'),
                _ => {}
            },
            Ok(Event::End(e)) => match e.local_name().as_ref() {
                "p" => out.push_str("\n\n"),
                "t" => in_text = false,
                _ => {}
            },
            Ok(Event::Text(t)) if in_text => out.push_str(&t.into_inner()),
            Ok(Event::CData(c)) if in_text => out.push_str(&c.into_inner()),
            Ok(Event::GeneralRef(r)) if in_text => {
                push_xml_reference(&mut out, &r.into_inner());
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    out
}

/// Resolve one XML reference body (`amp`, `#65`, `#x41`) into `out`; unknown
/// named entities stay literal (`&name;`).
fn push_xml_reference(out: &mut String, reference: &str) {
    if let Some(digits) = reference.strip_prefix('#') {
        let (digits, radix) = match digits.strip_prefix(['x', 'X']) {
            Some(hex) => (hex, 16),
            None => (digits, 10),
        };
        if let Ok(code) = u32::from_str_radix(digits, radix) {
            if let Some(c) = char::from_u32(code) {
                out.push(c);
            }
        }
        return;
    }
    match quick_xml::escape::resolve_predefined_entity(reference) {
        Some(value) => out.push_str(value),
        None => {
            out.push('&');
            out.push_str(reference);
            out.push(';');
        }
    }
}

/// Cap on the bytes handed to the pdf parser, checked before parsing: the
/// walker already read the file into memory, so this bounds what the parser
/// (and its internal stream decompression) is asked to chew on.
#[cfg(not(target_arch = "wasm32"))]
const PDF_MAX_INPUT_BYTES: u64 = 64 * 1024 * 1024;

/// Cap on the total extracted pdf text, in characters (the same 8x-budget
/// multiple as [`HTML_MAX_INPUT_CHARS`]): text past it is dropped, declared.
#[cfg(not(target_arch = "wasm32"))]
const PDF_MAX_TEXT_CHARS: usize = SOURCE_CHAR_BUDGET * 8;

#[cfg(not(target_arch = "wasm32"))]
impl Ingestor for PdfIngestor {
    fn extensions(&self) -> &'static [&'static str] {
        &["pdf"]
    }

    fn ingest_bytes(&self, namespace: &str, file: &str, bytes: &[u8]) -> Result<Vec<MemoryInput>> {
        if bytes.len() as u64 > PDF_MAX_INPUT_BYTES {
            return Err(Error::InvalidInput(format!(
                "pdf ingest: `{file}` is {} bytes, over the {PDF_MAX_INPUT_BYTES}-byte cap",
                bytes.len()
            )));
        }
        // A parser bug on adversarial input is a per-file skip, never an
        // aborted scan (no-op under `panic = "abort"`).
        let pages = std::panic::catch_unwind(|| pdf_extract::extract_text_from_mem_by_pages(bytes))
            .map_err(|_| Error::InvalidInput(format!("pdf ingest: parser panicked on `{file}`")))?
            .map_err(|e| Error::InvalidInput(format!("pdf ingest: `{file}`: {e}")))?;
        Ok(chunks_from_pages(
            namespace,
            file,
            &pages,
            PDF_MAX_TEXT_CHARS,
        ))
    }
}

/// Chunk extracted pdf pages keeping the real 1-based page number on every
/// chunk ([`META_PAGE`]) and capping the total text at `max_chars` (declared
/// truncation: text past the cap is dropped, later pages included). The chunk
/// index is global across pages, so keys stay `{file}#{n}` and a re-scan is
/// idempotent.
///
/// Lives outside the [`PdfIngestor`] impl so the page/cap accounting is
/// testable without going through a parser.
#[cfg(not(target_arch = "wasm32"))]
fn chunks_from_pages(
    namespace: &str,
    file: &str,
    pages: &[String],
    max_chars: usize,
) -> Vec<MemoryInput> {
    let mut inputs = Vec::new();
    let mut remaining = max_chars;
    let mut chunk_index = 0usize;
    for (page_index, page) in pages.iter().enumerate() {
        if remaining == 0 {
            break;
        }
        let text: String = page.chars().take(remaining).collect();
        remaining -= text.chars().count();
        for chunk in chunk_text(&text, DEFAULT_TARGET_CHARS, DEFAULT_OVERLAP_CHARS) {
            let mut input = MemoryInput::new(namespace, chunk_key(file, chunk_index), chunk);
            stamp_provenance(&mut input, file, chunk_index);
            input
                .metadata
                .insert(META_PAGE.to_string(), Value::Int(page_index as i64 + 1));
            inputs.push(input);
            chunk_index += 1;
        }
    }
    inputs
}

/// Cap on the html input handed to the state machine, in characters.
///
/// Markup inflates roughly 5-10x over the text it carries and the machine's
/// buffers are input-sized, so parsing is bounded at a constant multiple of
/// the scan budget ([`SOURCE_CHAR_BUDGET`]) instead of trusting the file size.
/// Crossing it truncates (declared); the file read itself is not bounded here.
const HTML_MAX_INPUT_CHARS: usize = SOURCE_CHAR_BUDGET * 8;

/// Longest prefix of `text` with at most `max` characters.
fn truncate_chars(text: &str, max: usize) -> &str {
    match text.char_indices().nth(max) {
        Some((byte, _)) => &text[..byte],
        None => text,
    }
}

/// Parse `content` as html, bounded to [`HTML_MAX_INPUT_CHARS`] and guarded
/// against parser panics. `None` is a parser panic: callers turn it into a
/// per-file `Err` ([`Ingestor::ingest`]) or an empty render
/// ([`Ingestor::render`]) so one file is skipped, never the whole scan. Under
/// `panic = "abort"` the guard is a no-op.
///
/// Shared by both paths so the bound and the guard cannot drift apart.
fn parse_html_guarded(content: &str) -> Option<(String, Option<String>)> {
    let bounded = truncate_chars(content, HTML_MAX_INPUT_CHARS);
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| parse_html(bounded))).ok()
}

/// State of the html stripper ([`parse_html`]).
enum HtmlState {
    /// Ordinary text: emit, decode references, watch for `<`.
    Text,
    /// Inside a tag or declaration: accumulate until the closing `>`.
    Tag { buf: String, quote: Option<char> },
    /// Inside `<!-- ... -->`.
    Comment,
    /// Inside `<script>`/`<style>`: skip until the matching closing tag.
    RawText { closing: &'static str },
    /// Inside `<title>`: collected as metadata, not emitted as body text.
    Title,
}

/// Strip html markup to plain text plus the first `<title>`.
///
/// Linear in the input; buffers are input-sized and the caller caps the input
/// ([`HTML_MAX_INPUT_CHARS`]). Never recurses: character references are
/// decoded once, so no entity-expansion bomb is possible.
fn parse_html(input: &str) -> (String, Option<String>) {
    let mut text = String::with_capacity(input.len());
    let mut title = String::new();
    let mut title_taken = false;
    let mut state = HtmlState::Text;
    let mut pos = 0;

    while pos < input.len() {
        let rest = &input[pos..];
        let Some(c) = rest.chars().next() else {
            break; // pos < len guarantees a char; defensive only
        };
        state = match state {
            HtmlState::Text => {
                if rest.starts_with("<!--") {
                    pos += 4;
                    HtmlState::Comment
                } else if c == '<' && starts_tag(rest) {
                    pos += 1;
                    HtmlState::Tag {
                        buf: String::new(),
                        quote: None,
                    }
                } else if c == '&' {
                    let (decoded, consumed) = decode_entity(rest);
                    text.push_str(&decoded);
                    pos += consumed;
                    HtmlState::Text
                } else {
                    // Html whitespace semantics: runs collapse in the final pass.
                    text.push(if c.is_whitespace() { ' ' } else { c });
                    pos += c.len_utf8();
                    HtmlState::Text
                }
            }
            HtmlState::Tag { mut buf, mut quote } => {
                if let Some(q) = quote {
                    if c == q {
                        quote = None;
                    }
                    pos += c.len_utf8();
                    HtmlState::Tag { buf, quote }
                } else if (c == '"' || c == '\'') && buf.trim_end().ends_with('=') {
                    pos += c.len_utf8();
                    HtmlState::Tag {
                        buf,
                        quote: Some(c),
                    }
                } else if c == '>' {
                    let tag = buf.trim().to_ascii_lowercase();
                    let (closing, name) = tag_name(&tag);
                    pos += 1;
                    if !closing && (name == "script" || name == "style") {
                        HtmlState::RawText {
                            closing: if name == "script" { "script" } else { "style" },
                        }
                    } else if !closing && name == "title" && !title_taken {
                        HtmlState::Title
                    } else {
                        if closing && name == "title" {
                            title_taken = true;
                        }
                        if is_block_tag(name) {
                            text.push('\n');
                        }
                        HtmlState::Text
                    }
                } else {
                    buf.push(c);
                    pos += c.len_utf8();
                    HtmlState::Tag { buf, quote }
                }
            }
            HtmlState::Comment => {
                if rest.starts_with("-->") {
                    pos += 3;
                    HtmlState::Text
                } else {
                    pos += c.len_utf8();
                    HtmlState::Comment
                }
            }
            HtmlState::RawText { closing } => {
                if c == '<' && starts_closing_tag(rest, closing) {
                    pos += 1;
                    HtmlState::Tag {
                        buf: String::new(),
                        quote: None,
                    }
                } else {
                    pos += c.len_utf8();
                    HtmlState::RawText { closing }
                }
            }
            HtmlState::Title => {
                if c == '<' && starts_closing_tag(rest, "title") {
                    pos += 1;
                    HtmlState::Tag {
                        buf: String::new(),
                        quote: None,
                    }
                } else if c == '&' {
                    let (decoded, consumed) = decode_entity(rest);
                    title.push_str(&decoded);
                    pos += consumed;
                    HtmlState::Title
                } else {
                    title.push(if c.is_whitespace() { ' ' } else { c });
                    pos += c.len_utf8();
                    HtmlState::Title
                }
            }
        };
    }

    (text, normalize_title(&title))
}

/// `(closing, lowercase name)` of a raw tag body (the text between `<` and `>`).
fn tag_name(tag: &str) -> (bool, &str) {
    let tag = tag.trim_start();
    let (closing, tag) = match tag.strip_prefix('/') {
        Some(rest) => (true, rest),
        None => (false, tag),
    };
    let name = tag
        .split(|c: char| c.is_whitespace() || c == '/')
        .next()
        .unwrap_or("");
    (closing, name)
}

/// Tags whose boundaries separate text blocks (paragraph-level html).
fn is_block_tag(name: &str) -> bool {
    matches!(
        name,
        "address"
            | "article"
            | "aside"
            | "blockquote"
            | "br"
            | "dd"
            | "div"
            | "dl"
            | "dt"
            | "figcaption"
            | "figure"
            | "footer"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "header"
            | "hr"
            | "li"
            | "main"
            | "nav"
            | "ol"
            | "p"
            | "pre"
            | "section"
            | "table"
            | "td"
            | "th"
            | "tr"
            | "ul"
    )
}

/// `rest` opens a tag (`<` followed by a letter, `/`, `!` or `?`); a bare `<`
/// in prose ("5 < 10") stays text instead of swallowing it until the next `>`.
fn starts_tag(rest: &str) -> bool {
    match rest.chars().nth(1) {
        Some(c) => c.is_ascii_alphabetic() || c == '/' || c == '!' || c == '?',
        None => false,
    }
}

/// `rest` opens the closing tag of `name`: `</name` followed by a tag
/// boundary (`>`, `/`, whitespace or end). ASCII-case-insensitive.
///
/// The boundary matters: `</scriptx>` does not close a `script` element, and
/// treating it as one would leak the rest of the script body as text.
/// Byte slicing is boundary-safe for ASCII names: UTF-8 lead/continuation
/// bytes are >= 0x80 and never equal an ASCII byte.
fn starts_closing_tag(rest: &str, name: &str) -> bool {
    if !rest.starts_with("</") {
        return false;
    }
    let Some(after) = rest.get(2..2 + name.len()) else {
        return false;
    };
    if !after.eq_ignore_ascii_case(name) {
        return false;
    }
    match rest[2 + name.len()..].chars().next() {
        Some(c) => c == '>' || c == '/' || c.is_whitespace(),
        None => true,
    }
}

/// Named character references decoded by the html ingestor: a subset of the
/// HTML5 table (the names that occur in prose). Unknown names stay literal.
const NAMED_ENTITIES: &[(&str, &str)] = &[
    ("amp", "&"),
    ("apos", "'"),
    ("copy", "©"),
    ("gt", ">"),
    ("hellip", "…"),
    ("lt", "<"),
    ("mdash", "—"),
    ("nbsp", " "),
    ("ndash", "–"),
    ("quot", "\""),
    ("reg", "®"),
    ("trade", "™"),
];

/// Decode one character reference at the start of `rest` (which begins with
/// `&`). Returns the text to emit and how many input bytes were consumed.
///
/// Non-recursive by construction: a reference is decoded once, so `&amp;lt;`
/// becomes `&lt;`, never `<` (no expansion bomb). An unknown or unparseable
/// reference emits the literal `&` and lets the rest of the text follow.
fn decode_entity(rest: &str) -> (String, usize) {
    /// Longest reference this decoder recognizes is `&hellip;` (8 bytes).
    const MAX_REFERENCE_CHARS: usize = 32;
    let Some(end) = rest
        .bytes()
        .take(MAX_REFERENCE_CHARS)
        .position(|b| b == b';')
    else {
        return ("&".to_string(), 1);
    };
    let name = &rest[1..end];
    if let Some(hex) = name.strip_prefix("#x").or_else(|| name.strip_prefix("#X")) {
        return decode_numeric(hex, 16, end + 1);
    }
    if let Some(dec) = name.strip_prefix('#') {
        return decode_numeric(dec, 10, end + 1);
    }
    match NAMED_ENTITIES.iter().find(|(key, _)| *key == name) {
        Some((_, value)) => ((*value).to_string(), end + 1),
        None => ("&".to_string(), 1),
    }
}

/// Numeric character reference → char (U+FFFD for NUL / out-of-range scalars,
/// literal `&` when the digits do not parse).
fn decode_numeric(digits: &str, radix: u32, consumed: usize) -> (String, usize) {
    // `from_str_radix` accepts a leading `+`; html does not (`&#+65;` is literal).
    if digits.is_empty() || digits.starts_with('+') {
        return ("&".to_string(), 1);
    }
    let Ok(code) = u32::from_str_radix(digits, radix) else {
        return ("&".to_string(), 1);
    };
    match char::from_u32(code) {
        Some('\0') | None => ("\u{FFFD}".to_string(), consumed),
        Some(c) => (c.to_string(), consumed),
    }
}

/// Collapse the stripped text into paragraph-separated lines: html whitespace
/// runs become one space, empty lines disappear, and block boundaries (the
/// `\n` pushed by [`is_block_tag`]) become blank-line paragraph breaks so the
/// chunker sees real units instead of one giant paragraph.
fn normalize_html_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for line in raw.lines() {
        if line.split_whitespace().next().is_none() {
            continue;
        }
        if !out.is_empty() {
            out.push_str("\n\n");
        }
        let mut first = true;
        for word in line.split_whitespace() {
            if !first {
                out.push(' ');
            }
            out.push_str(word);
            first = false;
        }
    }
    out
}

/// Max characters kept from a `<title>` capture. The title is stamped on
/// EVERY chunk's metadata, and metadata does not count against the scan
/// budget ([`SOURCE_CHAR_BUDGET`] bounds payload only), so it needs its own cap.
const TITLE_MAX_CHARS: usize = 256;

/// Collapse a `<title>` capture to one trimmed, capped line (`None` when empty).
fn normalize_title(title: &str) -> Option<String> {
    let normalized = title.split_whitespace().collect::<Vec<_>>().join(" ");
    if normalized.is_empty() {
        None
    } else {
        Some(normalized.chars().take(TITLE_MAX_CHARS).collect())
    }
}

/// Stamp mandatory provenance metadata on a chunk input.
fn stamp_provenance(input: &mut MemoryInput, file: &str, chunk_index: usize) {
    input
        .metadata
        .insert(META_SOURCE.to_string(), Value::String(file.to_string()));
    input.metadata.insert(META_PAGE.to_string(), Value::Int(0));
    input
        .metadata
        .insert(META_CHUNK.to_string(), Value::Int(chunk_index as i64));
}

/// Convert JSON scalar/list value to SDK typed `Value`. Nested objects are ignored (flat metadata contract).
fn json_to_sdk_value(val: &serde_json::Value) -> Option<Value> {
    match val {
        serde_json::Value::String(s) => Some(Value::String(s.clone())),
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Some(Value::Int(i))
            } else if let Some(u) = n.as_u64() {
                Some(Value::Int(u as i64))
            } else {
                n.as_f64().map(Value::Float)
            }
        }
        serde_json::Value::Bool(b) => Some(Value::Bool(*b)),
        serde_json::Value::Null => Some(Value::Null),
        serde_json::Value::Array(arr) => {
            if arr.is_empty() {
                Some(Value::ListString(Vec::new()))
            } else if arr.iter().all(|x| x.is_string()) {
                Some(Value::ListString(
                    arr.iter()
                        .filter_map(|x| x.as_str().map(str::to_string))
                        .collect(),
                ))
            } else if arr.iter().all(|x| x.is_i64()) {
                Some(Value::ListInt(
                    arr.iter().filter_map(|x| x.as_i64()).collect(),
                ))
            } else if arr.iter().all(|x| x.is_number()) {
                Some(Value::ListFloat(
                    arr.iter().filter_map(|x| x.as_f64()).collect(),
                ))
            } else if arr.iter().all(|x| x.is_boolean()) {
                Some(Value::ListBool(
                    arr.iter().filter_map(|x| x.as_bool()).collect(),
                ))
            } else {
                Some(Value::ListString(
                    arr.iter().map(|x| x.to_string()).collect(),
                ))
            }
        }
        serde_json::Value::Object(_) => None,
    }
}

/// Parse a CSV cell into typed `Value` (`Bool`, `Int`, `Float`, or `String`).
fn parse_csv_value(cell: &str) -> Value {
    let trimmed = cell.trim();
    if trimmed.eq_ignore_ascii_case("true") {
        Value::Bool(true)
    } else if trimmed.eq_ignore_ascii_case("false") {
        Value::Bool(false)
    } else if let Ok(i) = trimmed.parse::<i64>() {
        Value::Int(i)
    } else if let Ok(f) = trimmed.parse::<f64>() {
        Value::Float(f)
    } else {
        Value::String(trimmed.to_string())
    }
}

/// RFC 4180 CSV record parser with support for quotes and escaped quotes.
fn parse_csv_records(content: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut current_row = Vec::new();
    let mut current_field = String::new();
    let mut in_quotes = false;
    let mut chars = content.chars().peekable();

    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    current_field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                current_field.push(c);
            }
        } else {
            match c {
                '"' => in_quotes = true,
                ',' => {
                    current_row.push(current_field.trim().to_string());
                    current_field.clear();
                }
                '\r' => {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    current_row.push(current_field.trim().to_string());
                    current_field.clear();
                    if !current_row.iter().all(|s| s.is_empty()) {
                        rows.push(std::mem::take(&mut current_row));
                    } else {
                        current_row.clear();
                    }
                }
                '\n' => {
                    current_row.push(current_field.trim().to_string());
                    current_field.clear();
                    if !current_row.iter().all(|s| s.is_empty()) {
                        rows.push(std::mem::take(&mut current_row));
                    } else {
                        current_row.clear();
                    }
                }
                _ => current_field.push(c),
            }
        }
    }
    if !current_field.is_empty() || !current_row.is_empty() {
        current_row.push(current_field.trim().to_string());
        if !current_row.iter().all(|s| s.is_empty()) {
            rows.push(current_row);
        }
    }
    rows
}

/// Extract YAML or JSON frontmatter from markdown text.
fn extract_md_frontmatter(content: &str) -> (std::collections::HashMap<String, Value>, String) {
    let normalized = content.replace("\r\n", "\n");
    let mut meta = std::collections::HashMap::new();

    let lines: Vec<&str> = normalized.lines().collect();
    if lines.is_empty() || lines[0].trim() != "---" {
        return (meta, content.to_string());
    }

    let mut end_idx = None;
    for (i, line) in lines.iter().enumerate().skip(1) {
        if line.trim() == "---" {
            end_idx = Some(i);
            break;
        }
    }

    let Some(closing_idx) = end_idx else {
        return (meta, content.to_string());
    };

    let fm_lines = &lines[1..closing_idx];
    let fm_text = fm_lines.join("\n");
    let body_lines = &lines[closing_idx + 1..];
    let body = body_lines.join("\n").trim_start_matches('\n').to_string();

    // Try parsing as JSON first
    if let Ok(serde_json::Value::Object(map)) = serde_json::from_str::<serde_json::Value>(&fm_text)
    {
        for (k, v) in map {
            if let Some(val) = json_to_sdk_value(&v) {
                meta.insert(k, val);
            }
        }
        return (meta, body);
    }

    // Try parsing as YAML lines
    parse_yaml_into_metadata(&fm_text, &mut meta);
    (meta, body)
}

/// Parse simple YAML key-value pairs and lists into typed metadata.
fn parse_yaml_into_metadata(yaml: &str, meta: &mut std::collections::HashMap<String, Value>) {
    let mut current_list_key: Option<String> = None;
    let mut current_list_items: Vec<String> = Vec::new();

    for line in yaml.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        if let Some(item) = trimmed.strip_prefix('-') {
            let item_val = item.trim().trim_matches('"').trim_matches('\'').to_string();
            current_list_items.push(item_val);
            continue;
        }

        if let Some(key) = current_list_key.take() {
            meta.insert(
                key,
                Value::ListString(std::mem::take(&mut current_list_items)),
            );
        }

        if let Some((k, v)) = trimmed.split_once(':') {
            let key = k.trim().to_string();
            let v = v.trim();
            if v.is_empty() {
                current_list_key = Some(key);
            } else if v.starts_with('[') && v.ends_with(']') {
                let inner = &v[1..v.len() - 1];
                let items: Vec<String> = inner
                    .split(',')
                    .map(|s| s.trim().trim_matches('"').trim_matches('\'').to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
                meta.insert(key, Value::ListString(items));
            } else {
                let unquoted = v.trim_matches('"').trim_matches('\'');
                let val = if unquoted.eq_ignore_ascii_case("true") {
                    Value::Bool(true)
                } else if unquoted.eq_ignore_ascii_case("false") {
                    Value::Bool(false)
                } else if let Ok(i) = unquoted.parse::<i64>() {
                    Value::Int(i)
                } else if let Ok(f) = unquoted.parse::<f64>() {
                    Value::Float(f)
                } else {
                    Value::String(unquoted.to_string())
                };
                meta.insert(key, val);
            }
        }
    }

    if let Some(key) = current_list_key {
        if !current_list_items.is_empty() {
            meta.insert(key, Value::ListString(current_list_items));
        }
    }
}

/// Extract h1..h3 headings from markdown body.
fn extract_md_headings(
    body: &str,
) -> (Option<String>, Option<String>, Option<String>, Vec<String>) {
    let mut h1 = None;
    let mut h2 = None;
    let mut h3 = None;
    let mut headings = Vec::new();
    let mut in_code_block = false;

    for line in body.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            in_code_block = !in_code_block;
            continue;
        }
        if in_code_block {
            continue;
        }

        if let Some(text) = trimmed.strip_prefix("### ") {
            let title = text.trim().to_string();
            if h3.is_none() {
                h3 = Some(title.clone());
            }
            headings.push(title);
        } else if let Some(text) = trimmed.strip_prefix("## ") {
            let title = text.trim().to_string();
            if h2.is_none() {
                h2 = Some(title.clone());
            }
            headings.push(title);
        } else if let Some(text) = trimmed.strip_prefix("# ") {
            let title = text.trim().to_string();
            if h1.is_none() {
                h1 = Some(title.clone());
            }
            headings.push(title);
        }
    }

    (h1, h2, h3, headings)
}

/// Extract code block languages from markdown body.
fn extract_md_code_langs(body: &str) -> Vec<String> {
    let mut langs = Vec::new();
    for line in body.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("```") {
            let lang = rest.split_whitespace().next().unwrap_or("");
            if !lang.is_empty() && !langs.contains(&lang.to_string()) {
                langs.push(lang.to_string());
            }
        }
    }
    langs
}

/// Built-in registry in the declared cost order: txt → json → csv → md →
/// html → docx (+ pdf on non-wasm targets).
///
/// A scan accepts a file when ANY ingestor in the registry declares its
/// extension; extend this list as formats land.
pub fn default_ingestors() -> Vec<Box<dyn Ingestor>> {
    let registry: Vec<Box<dyn Ingestor>> = vec![
        Box::new(TxtIngestor),
        Box::new(JsonIngestor),
        Box::new(CsvIngestor),
        Box::new(MdIngestor),
        Box::new(HtmlIngestor),
        Box::new(DocxIngestor),
    ];
    // `pdf-extract` is host-only (declared under `cfg(not(wasm32))` in
    // Cargo.toml): wasm builds do not accept `.pdf` instead of shipping a
    // parser that cannot run there.
    #[cfg(not(target_arch = "wasm32"))]
    let registry = {
        let mut registry = registry;
        registry.push(Box::new(PdfIngestor));
        registry
    };
    registry
}

/// Scan `root` for files handled by `ingestors` and produce memory chunks with
/// mandatory provenance (`source`/`page`/`chunk`).
///
/// Semantics:
/// - traversal mirrors the wiki scanner (canonicalized root, containment
///   guard, deterministic order, unreadable/non-UTF-8 files skipped);
/// - each accepted file is dispatched to the first ingestor declaring its
///   extension; a per-file ingestion error skips that file with a trace log;
/// - [`SOURCE_CHAR_BUDGET`] bounds the **sum of emitted payload characters**
///   (chunk overlap included); the chunk that crosses the budget is truncated
///   to fit and the scan stops (declared truncation).
///
/// Only a missing/invalid `root` errors — partial ingestion is the documented
/// contract (mirrors [`super::sources::scan_local_sources`]).
pub fn scan_ingestable_sources(
    root: &Path,
    namespace: &str,
    ingestors: &[Box<dyn Ingestor>],
) -> Result<Vec<MemoryInput>> {
    let mut inputs = Vec::new();
    let mut budget = SOURCE_CHAR_BUDGET;
    collect_text_files(
        root,
        &|ext| ingestors.iter().any(|i| i.extensions().contains(&ext)),
        &mut |file, bytes| {
            let ext = extension_of(&file);
            let Some(ingestor) = ingestors.iter().find(|i| i.extensions().contains(&ext)) else {
                return true; // accept() already filtered; defensive only
            };
            match ingestor.ingest_bytes(namespace, &file, &bytes) {
                Ok(chunks) => {
                    for chunk in chunks {
                        let len = chunk.payload.chars().count();
                        if len >= budget {
                            // Budget exhausted: keep the cut that fits and stop
                            // the scan. `take` is the identity when the chunk
                            // fits exactly (`len == budget`).
                            let truncated = len > budget;
                            let mut chunk = chunk;
                            if truncated {
                                chunk.payload = chunk.payload.chars().take(budget).collect();
                            }
                            budget = 0;
                            inputs.push(chunk);
                            tracing::debug!(
                                file = %file,
                                truncated,
                                "ingest: budget exhausted — scan stopped"
                            );
                            return false;
                        }
                        budget -= len;
                        inputs.push(chunk);
                    }
                    true
                }
                Err(e) => {
                    tracing::warn!(file = %file, error = %e, "ingest: source skipped");
                    true
                }
            }
        },
    )?;
    Ok(inputs)
}

/// File extension of a forward-slash relative path (no dot; `""` when none).
pub(crate) fn extension_of(file: &str) -> &str {
    Path::new(file)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wiki::chunker::DEFAULT_TARGET_CHARS;
    use std::fs;

    fn temp_root() -> tempfile::TempDir {
        tempfile::tempdir().expect("tempdir")
    }

    fn write(root: &Path, rel: &str, content: &str) {
        let p = root.join(rel);
        fs::create_dir_all(p.parent().expect("parent")).expect("mkdir");
        fs::write(p, content).expect("write");
    }

    fn provenance(input: &MemoryInput) -> (String, i64, i64) {
        let source = match input.metadata.get(META_SOURCE) {
            Some(Value::String(s)) => s.clone(),
            other => panic!("missing `source` metadata: {other:?}"),
        };
        let page = match input.metadata.get(META_PAGE) {
            Some(Value::Int(i)) => *i,
            other => panic!("missing `page` metadata: {other:?}"),
        };
        let chunk = match input.metadata.get(META_CHUNK) {
            Some(Value::Int(i)) => *i,
            other => panic!("missing `chunk` metadata: {other:?}"),
        };
        (source, page, chunk)
    }

    // ── (a) proveniencia obligatoria por formato ──

    #[test]
    fn txt_ingestor_chunks_with_mandatory_provenance() {
        let inputs = TxtIngestor
            .ingest("docs", "notes/a.txt", "hello world")
            .expect("ingest");
        assert_eq!(inputs.len(), 1);
        assert_eq!(inputs[0].payload, "hello world");
        assert_eq!(inputs[0].key, "notes/a.txt#0");
        assert_eq!(provenance(&inputs[0]), ("notes/a.txt".to_string(), 0, 0));
    }

    #[test]
    fn ingest_bytes_default_decodes_utf8_and_rejects_binary() {
        // FIND-1108 RED-before-fix: `ingest_bytes` did not exist, so this test
        // could not compile against the old trait (the seam is the fix).
        let inputs = TxtIngestor
            .ingest_bytes("docs", "a.txt", b"hello bytes")
            .expect("utf-8 bytes");
        assert_eq!(inputs.len(), 1);
        assert_eq!(inputs[0].payload, "hello bytes");
        assert_eq!(provenance(&inputs[0]), ("a.txt".to_string(), 0, 0));

        let err = TxtIngestor
            .ingest_bytes("docs", "bin.txt", &[0xFF, 0xFE, 0xFD])
            .expect_err("non-UTF-8 with a text-only ingestor is a per-file error");
        assert!(matches!(err, Error::InvalidInput(_)), "{err:?}");
    }

    #[test]
    fn json_and_csv_ingestors_use_the_same_provenance_contract() {
        let json = JsonIngestor
            .ingest("docs", "data/b.json", r#"{"k": 1}"#)
            .expect("ingest json");
        assert_eq!(provenance(&json[0]), ("data/b.json".to_string(), 0, 0));

        let csv = CsvIngestor
            .ingest("docs", "tables/c.csv", "a,b\n1,2\n")
            .expect("ingest csv");
        assert_eq!(provenance(&csv[0]), ("tables/c.csv".to_string(), 0, 0));
    }

    // ── (b) chunking con overlap ──

    #[test]
    fn large_text_chunks_with_overlap_and_covers_all_content() {
        // Six 2_500-char paragraphs (blank-line separated) → two chunks; the
        // second opens with the 400-char tail of the first (chunker overlap).
        let paragraphs: Vec<String> = (0..6)
            .map(|i| format!("{}{i}", "p".repeat(2_499)))
            .collect();
        let text = paragraphs.join("\n\n");

        let inputs = TxtIngestor
            .ingest("docs", "big.txt", &text)
            .expect("ingest");
        assert_eq!(inputs.len(), 2, "12k target splits the 15k text in two");
        let first = &inputs[0].payload;
        let second = &inputs[1].payload;
        let first_len = first.chars().count();
        assert!(first_len <= DEFAULT_TARGET_CHARS);
        let tail: String = first.chars().skip(first_len.saturating_sub(400)).collect();
        assert!(
            second.starts_with(&tail),
            "second chunk must open with the 400-char overlap tail"
        );
        // Every paragraph is covered by at least one chunk (no data loss).
        for (i, para) in paragraphs.iter().enumerate() {
            let marker = format!("{}{i}", "p".repeat(10));
            assert!(
                inputs.iter().any(|c| c.payload.contains(&marker)),
                "paragraph {i} missing from the emitted chunks: {para:.20}…"
            );
        }
        assert_eq!(provenance(&inputs[1]).2, 1, "chunk index increments");
    }

    // ── (c) dispatch por extensión + skip de no soportados/vacíos ──

    #[test]
    fn unknown_extension_and_empty_content_are_skipped() {
        let root = temp_root();
        write(root.path(), "keep.txt", "real content");
        write(root.path(), "skip.bin", "not handled");
        write(root.path(), "empty.txt", "");

        let inputs =
            scan_ingestable_sources(root.path(), "docs", &default_ingestors()).expect("scan");

        assert_eq!(inputs.len(), 1);
        assert_eq!(inputs[0].key, "keep.txt#0");
    }

    #[test]
    fn dispatch_picks_ingestor_by_extension_from_the_registry() {
        struct FooIngestor;
        impl Ingestor for FooIngestor {
            fn extensions(&self) -> &'static [&'static str] {
                &["foo"]
            }
        }
        let root = temp_root();
        write(root.path(), "a.foo", "foo content");
        write(root.path(), "b.txt", "txt content");

        let registry: Vec<Box<dyn Ingestor>> = vec![Box::new(FooIngestor)];
        let inputs = scan_ingestable_sources(root.path(), "docs", &registry).expect("scan");

        assert_eq!(inputs.len(), 1, "only the registered extension is scanned");
        assert_eq!(inputs[0].key, "a.foo#0");
    }

    #[test]
    fn subdirectory_paths_stay_forward_slash_relative() {
        let root = temp_root();
        write(root.path(), "sub/dir/page.txt", "nested");

        let inputs =
            scan_ingestable_sources(root.path(), "docs", &default_ingestors()).expect("scan");

        assert_eq!(inputs.len(), 1);
        let (source, _, _) = provenance(&inputs[0]);
        assert_eq!(source, "sub/dir/page.txt");
        assert!(!inputs[0].key.contains('\\'), "keys are OS-stable");
        assert_eq!(inputs[0].key, "sub/dir/page.txt#0");
    }

    #[test]
    fn scan_is_deterministic_across_runs() {
        let root = temp_root();
        for i in 0..5 {
            write(root.path(), &format!("f{i}.txt"), &format!("content {i}"));
        }
        let first = scan_ingestable_sources(root.path(), "docs", &default_ingestors())
            .expect("scan 1")
            .into_iter()
            .map(|i| i.key)
            .collect::<Vec<_>>();
        let second = scan_ingestable_sources(root.path(), "docs", &default_ingestors())
            .expect("scan 2")
            .into_iter()
            .map(|i| i.key)
            .collect::<Vec<_>>();
        assert_eq!(first, second);
        assert!(first.iter().any(|k| k == "f0.txt#0"));
    }

    #[test]
    fn nonexistent_root_is_a_clear_error() {
        let err = scan_ingestable_sources(
            Path::new("Z:/definitely/not/here"),
            "docs",
            &default_ingestors(),
        )
        .expect_err("scan must fail");
        assert!(
            matches!(err, crate::error::Error::InvalidInput(_)),
            "{err:?}"
        );
    }

    // ── MGR-25: Ingestores Estructurados Nativos (JSON/JSONL, CSV, Markdown) ──

    #[test]
    fn test_mgr25_json_ingestor_typed_metadata() {
        let json_content = r#"{
            "title": "VantaDB Paper",
            "version": 2,
            "score": 9.85,
            "published": true,
            "tags": ["database", "rust", "hnsw"]
        }"#;

        let inputs = JsonIngestor
            .ingest("docs", "papers/paper.json", json_content)
            .expect("ingest json");
        assert_eq!(inputs.len(), 1);
        let input = &inputs[0];
        assert_eq!(provenance(input), ("papers/paper.json".to_string(), 0, 0));
        assert_eq!(
            input.metadata.get("title"),
            Some(&Value::String("VantaDB Paper".into()))
        );
        assert_eq!(input.metadata.get("version"), Some(&Value::Int(2)));
        assert_eq!(input.metadata.get("score"), Some(&Value::Float(9.85)));
        assert_eq!(input.metadata.get("published"), Some(&Value::Bool(true)));
        assert_eq!(
            input.metadata.get("tags"),
            Some(&Value::ListString(vec![
                "database".into(),
                "rust".into(),
                "hnsw".into()
            ]))
        );

        // JSONL (line-delimited JSON)
        let jsonl_content = "{\"id\": 1, \"name\": \"alpha\"}\n{\"id\": 2, \"name\": \"beta\"}\n";
        let jsonl_inputs = JsonIngestor
            .ingest("docs", "items.jsonl", jsonl_content)
            .expect("ingest jsonl");
        assert_eq!(jsonl_inputs.len(), 2);
        assert_eq!(jsonl_inputs[0].key, "items.jsonl#0");
        assert_eq!(jsonl_inputs[0].metadata.get("id"), Some(&Value::Int(1)));
        assert_eq!(
            jsonl_inputs[0].metadata.get("name"),
            Some(&Value::String("alpha".into()))
        );
        assert_eq!(jsonl_inputs[1].key, "items.jsonl#1");
        assert_eq!(jsonl_inputs[1].metadata.get("id"), Some(&Value::Int(2)));
        assert_eq!(
            jsonl_inputs[1].metadata.get("name"),
            Some(&Value::String("beta".into()))
        );
    }

    #[test]
    fn test_mgr25_csv_ingestor_typed_columns() {
        let csv_content = "name,age,score,active\nAlice,30,95.5,true\nBob,25,88.0,false\n";
        let inputs = CsvIngestor
            .ingest("docs", "tables/users.csv", csv_content)
            .expect("ingest csv");
        assert_eq!(inputs.len(), 2);

        let row0 = &inputs[0];
        assert_eq!(row0.key, "tables/users.csv#0");
        assert_eq!(provenance(row0), ("tables/users.csv".to_string(), 0, 0));
        assert_eq!(
            row0.metadata.get("name"),
            Some(&Value::String("Alice".into()))
        );
        assert_eq!(row0.metadata.get("age"), Some(&Value::Int(30)));
        assert_eq!(row0.metadata.get("score"), Some(&Value::Float(95.5)));
        assert_eq!(row0.metadata.get("active"), Some(&Value::Bool(true)));

        let row1 = &inputs[1];
        assert_eq!(row1.key, "tables/users.csv#1");
        assert_eq!(provenance(row1), ("tables/users.csv".to_string(), 0, 1));
        assert_eq!(
            row1.metadata.get("name"),
            Some(&Value::String("Bob".into()))
        );
        assert_eq!(row1.metadata.get("age"), Some(&Value::Int(25)));
        assert_eq!(row1.metadata.get("score"), Some(&Value::Float(88.0)));
        assert_eq!(row1.metadata.get("active"), Some(&Value::Bool(false)));
    }

    #[test]
    fn test_mgr25_md_ingestor_headings_frontmatter_code_blocks() {
        let md_content = r#"---
title: Vanta Architecture
version: 1
draft: false
rating: 4.9
tags:
  - storage
  - vector
---

# VantaDB Architecture

Welcome to VantaDB.

## Storage Layer

Underlying storage uses Fjall/RocksDB engines.

```rust
fn init_engine() -> Result<()> {
    Ok(())
}
```

### Ingestion Details

Fast streaming ingestion.
"#;

        let inputs = MdIngestor
            .ingest("docs", "arch.md", md_content)
            .expect("ingest md");
        assert_eq!(inputs.len(), 1);
        let doc = &inputs[0];
        assert_eq!(provenance(doc), ("arch.md".to_string(), 0, 0));

        // Frontmatter fields
        assert_eq!(
            doc.metadata.get("title"),
            Some(&Value::String("Vanta Architecture".into()))
        );
        assert_eq!(doc.metadata.get("version"), Some(&Value::Int(1)));
        assert_eq!(doc.metadata.get("draft"), Some(&Value::Bool(false)));
        assert_eq!(doc.metadata.get("rating"), Some(&Value::Float(4.9)));
        assert_eq!(
            doc.metadata.get("tags"),
            Some(&Value::ListString(vec!["storage".into(), "vector".into()]))
        );

        // Hierarchical headings
        assert_eq!(
            doc.metadata.get("h1"),
            Some(&Value::String("VantaDB Architecture".into()))
        );
        assert_eq!(
            doc.metadata.get("h2"),
            Some(&Value::String("Storage Layer".into()))
        );
        assert_eq!(
            doc.metadata.get("h3"),
            Some(&Value::String("Ingestion Details".into()))
        );

        // Code blocks
        assert_eq!(
            doc.metadata.get("lang"),
            Some(&Value::String("rust".into()))
        );
        assert_eq!(
            doc.metadata.get("code_langs"),
            Some(&Value::ListString(vec!["rust".into()]))
        );
    }

    #[test]
    fn test_mgr25_relational_filtering_in_embedded() {
        use crate::sdk::types::{FilterOp, MemoryFilterItem, MemoryListOptions};
        use crate::storage::StorageEngine;
        use std::sync::Arc;

        let temp = temp_root();
        let engine = Arc::new(
            StorageEngine::open(temp.path().to_str().expect("path")).expect("open engine"),
        );
        let embedded = crate::sdk::Embedded::from_engine(engine);
        let ns = "test_mgr25_filters";

        // Ingest CSV rows
        let csv =
            "name,age,score,active\nAlice,30,95.5,true\nBob,18,72.0,false\nCharlie,25,88.5,true\n";
        let csv_inputs = CsvIngestor
            .ingest(ns, "users.csv", csv)
            .expect("csv ingest");
        for input in csv_inputs {
            embedded.put(input).expect("put csv row");
        }

        // Ingest Markdown
        let md = "---\nlang_meta: rust\nactive: true\n---\n# Guide\n```rust\nfn f(){}\n```\n";
        let md_inputs = MdIngestor.ingest(ns, "guide.md", md).expect("md ingest");
        for input in md_inputs {
            embedded.put(input).expect("put md");
        }

        // Filter 1: Int filter (age >= 25)
        let filter_int = vec![MemoryFilterItem {
            field: "age".to_string(),
            op: FilterOp::Gte,
            value: Value::Int(25),
        }];
        let res_int = embedded
            .list(
                ns,
                MemoryListOptions {
                    filter_ops: Some(filter_int),
                    ..Default::default()
                },
            )
            .expect("list int filter");
        // Alice (30) and Charlie (25) match
        assert_eq!(res_int.records.len(), 2);

        // Filter 2: Float filter (score > 90.0)
        let filter_float = vec![MemoryFilterItem {
            field: "score".to_string(),
            op: FilterOp::Gt,
            value: Value::Float(90.0),
        }];
        let res_float = embedded
            .list(
                ns,
                MemoryListOptions {
                    filter_ops: Some(filter_float),
                    ..Default::default()
                },
            )
            .expect("list float filter");
        // Only Alice (95.5) matches
        assert_eq!(res_float.records.len(), 1);
        assert_eq!(
            res_float.records[0].metadata.get("name"),
            Some(&Value::String("Alice".into()))
        );

        // Filter 3: Bool filter (active == true)
        let filter_bool = vec![MemoryFilterItem {
            field: "active".to_string(),
            op: FilterOp::Eq,
            value: Value::Bool(true),
        }];
        let res_bool = embedded
            .list(
                ns,
                MemoryListOptions {
                    filter_ops: Some(filter_bool),
                    ..Default::default()
                },
            )
            .expect("list bool filter");
        // Alice, Charlie, and guide.md match
        assert_eq!(res_bool.records.len(), 3);

        // Filter 4: String filter (lang == "rust")
        let filter_str = vec![MemoryFilterItem {
            field: "lang".to_string(),
            op: FilterOp::Eq,
            value: Value::String("rust".into()),
        }];
        let res_str = embedded
            .list(
                ns,
                MemoryListOptions {
                    filter_ops: Some(filter_str),
                    ..Default::default()
                },
            )
            .expect("list str filter");
        assert_eq!(res_str.records.len(), 1);
        assert_eq!(res_str.records[0].key, "guide.md#0");
    }

    // ── FIND-298: ingestor html (sin dep nueva) ──

    #[test]
    fn html_ingestor_strips_tags_decodes_entities_and_extracts_title() {
        let html = concat!(
            "<!DOCTYPE html>\n",
            "<html><head><title>A &amp; B</title>",
            "<style>body { color: red; }</style></head>\n",
            "<body>\n",
            "  <h1>Hello</h1>\n",
            "  <p>World &lt;tag&gt; &#65;&#x42; &nbsp;end</p>\n",
            "  <script>var hidden = \"<p>not text</p>\";</script>\n",
            "  <!-- a comment that must vanish -->\n",
            "</body></html>",
        );

        let inputs = HtmlIngestor
            .ingest("docs", "page.html", html)
            .expect("ingest");

        assert_eq!(inputs.len(), 1);
        let doc = &inputs[0];
        assert_eq!(provenance(doc), ("page.html".to_string(), 0, 0));
        assert!(doc.payload.contains("Hello"), "{}", doc.payload);
        assert!(
            doc.payload.contains("World <tag> AB end"),
            "{}",
            doc.payload
        );
        assert!(
            !doc.payload.contains("not text"),
            "script bodies are skipped"
        );
        assert!(
            !doc.payload.contains("color: red"),
            "style bodies are skipped"
        );
        assert!(!doc.payload.contains("comment"), "comments are skipped");
        assert_eq!(
            doc.metadata.get("title"),
            Some(&Value::String("A & B".to_string()))
        );
    }

    #[test]
    fn html_block_tags_become_paragraph_breaks() {
        let inputs = HtmlIngestor
            .ingest("docs", "p.html", "<p>one</p><p>two</p>")
            .expect("ingest");
        assert_eq!(inputs[0].payload, "one\n\ntwo");
    }

    #[test]
    fn html_entities_decode_once_never_recursively() {
        let inputs = HtmlIngestor
            .ingest(
                "docs",
                "e.html",
                "<p>&amp;lt; &bogus; &#xZZ; &#0; &#+65;</p>",
            )
            .expect("ingest");
        let payload = &inputs[0].payload;
        assert!(payload.contains("&lt;"), "one pass only: {payload}");
        assert!(!payload.contains('<'), "no recursive expansion: {payload}");
        assert!(
            payload.contains("&bogus;"),
            "unknown names stay literal: {payload}"
        );
        assert!(
            payload.contains("&#xZZ;"),
            "unparseable numeric reference stays literal: {payload}"
        );
        assert!(
            payload.contains("&#+65;"),
            "signed numeric reference stays literal: {payload}"
        );
        assert!(
            payload.contains('\u{FFFD}'),
            "invalid scalar becomes U+FFFD: {payload}"
        );
    }

    #[test]
    fn malformed_html_never_panics() {
        let cases = [
            "<div class=\"x",
            "<!-- open comment",
            "<script>var x = 1;",
            "<title>unclosed",
            "<<<>>>",
            "<a href='x>y'>z</a>",
            "<",
            "&",
            "</>",
            "<p>text",
        ];
        for case in cases {
            let out = HtmlIngestor.ingest("docs", "m.html", case);
            assert!(
                out.is_ok(),
                "case {case:?} must neither panic nor error: {out:?}"
            );
        }
    }

    #[test]
    fn html_raw_text_needs_a_real_closing_tag_and_bare_lt_stays_text() {
        let inputs = HtmlIngestor
            .ingest(
                "docs",
                "raw.html",
                "<p>5 < 10</p><script>a = '</scriptx>'; leak()</script><p>after</p>",
            )
            .expect("ingest");
        let payload = &inputs[0].payload;
        assert!(payload.contains("5 < 10"), "bare `<` stays text: {payload}");
        assert!(
            !payload.contains("leak"),
            "`</scriptx>` must not close script: {payload}"
        );
        assert!(payload.contains("after"), "{payload}");
    }

    #[test]
    fn html_unclosed_title_capture_is_capped() {
        let mut html = String::from("<p>body</p><title>");
        html.push_str(&"t".repeat(TITLE_MAX_CHARS * 4));

        let inputs = HtmlIngestor
            .ingest("docs", "t.html", &html)
            .expect("ingest");

        let title = match inputs[0].metadata.get("title") {
            Some(Value::String(s)) => s.clone(),
            other => panic!("missing `title` metadata: {other:?}"),
        };
        assert_eq!(
            title.chars().count(),
            TITLE_MAX_CHARS,
            "an unclosed <title> is capped, not the whole file"
        );
    }

    #[test]
    fn html_unquoted_attribute_apostrophe_does_not_swallow_text() {
        let inputs = HtmlIngestor
            .ingest("docs", "q.html", "<div title=it's>Hello</div>")
            .expect("ingest");
        assert!(
            inputs[0].payload.contains("Hello"),
            "an apostrophe in an unquoted value must not open a quote: {}",
            inputs[0].payload
        );
    }

    #[test]
    fn html_without_text_yields_no_chunks() {
        let inputs = HtmlIngestor
            .ingest(
                "docs",
                "empty.html",
                "<html><body><script>x</script></body></html>",
            )
            .expect("ingest");
        assert!(inputs.is_empty());
    }

    #[test]
    fn html_input_is_capped_before_parsing() {
        let mut html = String::from("<p>");
        html.push_str(&"a".repeat(HTML_MAX_INPUT_CHARS));
        html.push_str("NEEDLE</p>");

        let inputs = HtmlIngestor
            .ingest("docs", "big.html", &html)
            .expect("ingest");

        assert!(!inputs.is_empty(), "the capped prefix still ingests");
        assert!(
            inputs.iter().all(|i| !i.payload.contains("NEEDLE")),
            "content past the cap must not be parsed"
        );
    }

    #[test]
    fn default_registry_declares_text_html_and_binary_formats() {
        let extensions: Vec<&str> = default_ingestors()
            .iter()
            .flat_map(|i| i.extensions().iter().copied())
            .collect();
        for ext in [
            "txt", "json", "jsonl", "csv", "md", "markdown", "html", "htm", "docx",
        ] {
            assert!(extensions.contains(&ext), "missing {ext}: {extensions:?}");
        }
        // pdf-extract is host-only: wasm builds must not advertise `.pdf`.
        #[cfg(not(target_arch = "wasm32"))]
        assert!(extensions.contains(&"pdf"), "{extensions:?}");
        #[cfg(target_arch = "wasm32")]
        assert!(
            !extensions.contains(&"pdf"),
            "pdf is host-only: {extensions:?}"
        );
    }

    // ── FIND-1108: ingest_bytes + docx ──

    /// Build a minimal OOXML package in memory: the one entry the docx
    /// ingestor reads plus a filler entry, deflated like a real docx.
    fn build_docx(document_xml: &str) -> Vec<u8> {
        use std::io::Write;
        let mut buf = Vec::new();
        {
            let mut zip = zip::ZipWriter::new(std::io::Cursor::new(&mut buf));
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            zip.start_file("[Content_Types].xml", options)
                .expect("start filler");
            zip.write_all(b"<Types/>").expect("write filler");
            zip.start_file(DOCX_DOCUMENT_XML, options)
                .expect("start document");
            zip.write_all(document_xml.as_bytes())
                .expect("write document");
            zip.finish().expect("finish zip");
        }
        buf
    }

    #[test]
    fn docx_ingestor_extracts_paragraph_text_with_provenance() {
        let xml = concat!(
            r#"<?xml version="1.0"?><w:document xmlns:w="x"><w:body>"#,
            "<w:p><w:r><w:t>First &amp; second</w:t></w:r></w:p>",
            "<w:p><w:r><w:t>A&#66;C</w:t></w:r><w:r><w:t> tail</w:t></w:r></w:p>",
            "</w:body></w:document>",
        );
        let inputs = DocxIngestor
            .ingest_bytes("docs", "report.docx", &build_docx(xml))
            .expect("docx ingest");
        assert_eq!(inputs.len(), 1);
        assert!(
            inputs[0].payload.contains("First & second"),
            "entities resolved, runs concatenated: {}",
            inputs[0].payload
        );
        assert!(
            inputs[0].payload.contains("ABC tail"),
            "character references resolved across runs: {}",
            inputs[0].payload
        );
        assert_eq!(provenance(&inputs[0]), ("report.docx".to_string(), 0, 0));
    }

    #[test]
    fn docx_zip_bomb_is_rejected_before_decompression() {
        // 1 KiB of repeated text deflates to a handful of bytes; a 512-byte
        // entry cap must reject it from the central directory, never inflating.
        let docx = build_docx(&format!("<w:p><w:t>{}</w:t></w:p>", "a".repeat(1024)));
        let caps = DocxCaps {
            max_entry: 512,
            max_total: 4_096,
            max_entries: 16,
        };
        let err = extract_docx_text_capped(&docx, caps).expect_err("entry over the cap");
        assert!(
            err.to_string().contains("decompression bomb guard"),
            "{err}"
        );

        // The total cap fires the same guard even when every entry fits.
        let caps = DocxCaps {
            max_entry: 4_096,
            max_total: 600,
            max_entries: 16,
        };
        let err = extract_docx_text_capped(&docx, caps).expect_err("total over the cap");
        assert!(
            err.to_string().contains("decompression bomb guard"),
            "{err}"
        );

        // The archive itself is capped before the central directory is parsed.
        let caps = DocxCaps {
            max_entry: 4_096,
            max_total: 8,
            max_entries: 16,
        };
        let err = extract_docx_text_capped(&docx, caps).expect_err("input over the cap");
        assert!(err.to_string().contains("byte cap"), "{err}");
    }

    #[test]
    fn docx_missing_document_xml_is_a_per_file_error() {
        use std::io::Write;
        let mut buf = Vec::new();
        {
            let mut zip = zip::ZipWriter::new(std::io::Cursor::new(&mut buf));
            zip.start_file("other.txt", zip::write::SimpleFileOptions::default())
                .expect("start");
            zip.write_all(b"x").expect("write");
            zip.finish().expect("finish");
        }
        let err = DocxIngestor
            .ingest_bytes("docs", "bad.docx", &buf)
            .expect_err("no document.xml");
        assert!(matches!(err, Error::InvalidInput(_)), "{err:?}");
        assert!(err.to_string().contains(DOCX_DOCUMENT_XML), "{err}");
    }

    #[test]
    fn docx_malformed_archive_or_xml_never_panics() {
        let err = DocxIngestor
            .ingest_bytes("docs", "fake.docx", b"PK not really a zip")
            .expect_err("not a zip");
        assert!(matches!(err, Error::InvalidInput(_)), "{err:?}");

        let inputs = DocxIngestor
            .ingest_bytes(
                "docs",
                "broken.docx",
                &build_docx("<w:p><w:t>kept</w:t></w:r><broken"),
            )
            .expect("best-effort text");
        assert!(
            inputs[0].payload.contains("kept"),
            "the text parsed before the malformed tail survives: {}",
            inputs[0].payload
        );
    }

    // ── FIND-1108: pdf ──

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn pdf_page_chunks_keep_real_page_numbers_and_cap_text() {
        let pages = vec!["page one".to_string(), "page two".to_string()];
        let inputs = chunks_from_pages("docs", "a.pdf", &pages, 1_000);
        assert_eq!(inputs.len(), 2);
        assert_eq!(provenance(&inputs[0]), ("a.pdf".to_string(), 1, 0));
        assert_eq!(inputs[0].key, "a.pdf#0");
        assert_eq!(provenance(&inputs[1]), ("a.pdf".to_string(), 2, 1));
        assert_eq!(inputs[1].key, "a.pdf#1");

        // The cap drops text (and later pages) once exhausted, declared.
        let capped = chunks_from_pages("docs", "a.pdf", &pages, 5);
        assert_eq!(capped.len(), 1);
        assert_eq!(capped[0].payload, "page", "the chunker trims the cut");
        assert_eq!(provenance(&capped[0]).1, 1);
    }

    /// Minimal valid multi-page PDF (uncompressed content streams, Helvetica),
    /// with a correct xref table computed from the actual byte offsets.
    #[cfg(not(target_arch = "wasm32"))]
    fn build_pdf(pages: &[&str]) -> Vec<u8> {
        // Object 1 = catalog, 2 = pages, 3 = font, then per page: page, content.
        let page_ids: Vec<usize> = (0..pages.len()).map(|i| 4 + i * 2).collect();
        let kids = page_ids
            .iter()
            .map(|id| format!("{id} 0 R"))
            .collect::<Vec<_>>()
            .join(" ");
        let mut objects: Vec<String> = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            format!("<< /Type /Pages /Kids [{kids}] /Count {} >>", pages.len()),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
        ];
        for (i, text) in pages.iter().enumerate() {
            let content = format!("BT /F1 24 Tf 72 700 Td ({text}) Tj ET");
            objects.push(format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
                 /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>",
                page_ids[i] + 1
            ));
            objects.push(format!(
                "<< /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            ));
        }
        let mut out = String::from("%PDF-1.4\n");
        let mut offsets = Vec::new();
        for (i, obj) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.push_str(&format!("{} 0 obj\n{obj}\nendobj\n", i + 1));
        }
        let xref_start = out.len();
        out.push_str(&format!(
            "xref\n0 {}\n0000000000 65535 f \n",
            objects.len() + 1
        ));
        for offset in offsets {
            out.push_str(&format!("{offset:010} 00000 n \n"));
        }
        out.push_str(&format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_start}\n%%EOF\n",
            objects.len() + 1
        ));
        out.into_bytes()
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn pdf_ingestor_extracts_text_with_real_page_numbers() {
        let pdf = build_pdf(&["Hello page one", "Hello page two"]);
        let inputs = PdfIngestor
            .ingest_bytes("docs", "report.pdf", &pdf)
            .expect("pdf ingest");
        assert_eq!(inputs.len(), 2, "one chunk per tiny page: {inputs:?}");
        assert!(
            inputs[0].payload.contains("Hello page one"),
            "{}",
            inputs[0].payload
        );
        assert_eq!(provenance(&inputs[0]), ("report.pdf".to_string(), 1, 0));
        assert!(
            inputs[1].payload.contains("Hello page two"),
            "{}",
            inputs[1].payload
        );
        assert_eq!(provenance(&inputs[1]), ("report.pdf".to_string(), 2, 1));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn pdf_malformed_input_is_a_per_file_error_not_a_panic() {
        let err = PdfIngestor
            .ingest_bytes("docs", "broken.pdf", b"%PDF-1.4 not really a pdf")
            .expect_err("unparseable pdf");
        assert!(matches!(err, Error::InvalidInput(_)), "{err:?}");
    }
}
