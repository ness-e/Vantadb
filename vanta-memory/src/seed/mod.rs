//! Seed/import: bootstrap a VantaDB memory store with initial skills and a
//! persona document (MEM-39, plan P29 Task 4).
//!
//! Idempotent by content-hash (MEM-06/MEM-17 pattern): re-importing the same
//! seed file never duplicates records — identical skill content is skipped,
//! an unchanged persona is left untouched. Counts report what each run
//! actually did (`created` / `updated` / `unchanged`).
//!
//! Persistence parity:
//! - skills → `skills_extract/<sanitized scope>` with the exact `StoredSkill`
//!   payload shape written by MEM-06's sink, so existing readers see them.
//! - persona → `persona/<sanitized session_key>` / key `persona.md` as a
//!   `PersonaRecord`, readable by `get_persona`.
//!
//! Note: seeded persona content is operator-provided (trusted file), so it
//! bypasses the LLM-output XML escaping of the generator.

pub mod input;
pub mod md_import;

pub use input::{parse_seed_input, SeedInput, SeedPersona, SeedSkill};
pub use md_import::{import_md_dir, MdImportError, MD_IMPORT_SCHEMA_VERSION};

use crate::core::conversation::{now_ms, sanitize_component, sanitize_key};
use crate::core::persona::{get_persona, persona_namespace, PersonaRecord, PERSONA_KEY};
use crate::core::prompts::l1_extraction::epoch_ms_to_rfc3339;
use crate::core::skill::conversation_add::sink::StoredSkill;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use thiserror::Error;
use vantadb::sdk::{Embedded, MemoryInput, MemoryMetadata};

/// Errors surfaced by the seed/import layer.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum SeedError {
    /// Seed file could not be read.
    #[error("seed file io: {0}")]
    Io(#[from] std::io::Error),
    /// Seed document failed to parse as JSON.
    #[error("seed json: {0}")]
    Json(#[from] serde_json::Error),
    /// Seed document is structurally invalid.
    #[error("seed validation: {0}")]
    Validation(String),
    /// Underlying VantaDB storage error.
    #[error("vantadb: {0}")]
    Vanta(#[from] vantadb::error::Error),
    /// Persona layer error (read/write of the persona record).
    #[error("persona: {0}")]
    Persona(#[from] crate::core::persona::PersonaError),
}

/// What one import run actually did (MEM-06 `SkillSinkCounts` parity).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SeedCounts {
    /// New records written.
    pub created: usize,
    /// Existing records whose content changed.
    pub updated: usize,
    /// Records skipped because their content hash matched.
    pub unchanged: usize,
    /// Informational wikilinks (`[[ns/key]]`) without a destination record
    /// (VER-06, MD import only; always 0 for JSON seed imports). Counts link
    /// occurrences, not distinct targets.
    pub links_unresolved: usize,
}

impl std::fmt::Display for SeedCounts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "created={}, updated={}, unchanged={}, links_unresolved={}",
            self.created, self.updated, self.unchanged, self.links_unresolved
        )
    }
}

/// Load, validate and import a seed JSON file.
///
/// Native only: reads the file with `std::fs`. On wasm32-unknown-unknown there
/// is no filesystem, so the stub returns an explicit error — use
/// [`import_seed_str`] with content you already have.
#[cfg(not(target_arch = "wasm32"))]
pub fn import_seed_file(db: &Embedded, path: &std::path::Path) -> Result<SeedCounts, SeedError> {
    let raw = std::fs::read_to_string(path)?;
    import_seed_str(db, &raw)
}

/// wasm32-unknown-unknown stub of [`import_seed_file`]: no filesystem, so the
/// failure is explicit instead of an opaque runtime error (FIND-255).
#[cfg(target_arch = "wasm32")]
pub fn import_seed_file(_db: &Embedded, _path: &std::path::Path) -> Result<SeedCounts, SeedError> {
    Err(SeedError::Io(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "seed file import needs std::fs, unavailable on wasm32-unknown-unknown; use import_seed_str",
    )))
}

/// Validate and import a seed document from raw JSON text.
pub fn import_seed_str(db: &Embedded, raw: &str) -> Result<SeedCounts, SeedError> {
    let seed = parse_seed_input(raw)?;
    import_seed(db, &seed)
}

/// Import an already-parsed seed document. Idempotent: replaying the same
/// document returns all-`unchanged` counts without writing.
pub fn import_seed(db: &Embedded, seed: &SeedInput) -> Result<SeedCounts, SeedError> {
    let mut counts = SeedCounts::default();
    for skill in &seed.skills {
        apply_skill(db, &seed.scope, skill, now_ms(), &mut counts)?;
    }
    if let Some(persona) = &seed.persona {
        apply_persona(db, persona, now_ms(), &mut counts)?;
    }
    Ok(counts)
}

/// `skills_extract/<scope>` — same namespace as the MEM-06 skill sink.
fn skills_namespace(scope: &str) -> String {
    format!("skills_extract/{}", sanitize_component(scope, 64, false))
}

/// Public test helper: render a memory record as a Markdown string with the
/// same frontmatter shape produced by `cli_handlers::export_md`. Used by
/// integration tests in `tests/md_roundtrip.rs` to avoid a hard dependency
/// on the core crate's internal types.
pub fn test_render_md(record: &vantadb::sdk::MemoryRecord) -> String {
    let mut meta_obj = serde_json::Map::new();
    for (k, v) in record.metadata.iter() {
        meta_obj.insert(k.clone(), value_to_plain_json(v));
    }
    let fm = serde_json::json!({
        "schema_version": crate::seed::md_import::MD_IMPORT_SCHEMA_VERSION,
        "namespace": record.namespace,
        "key": record.key,
        "version": record.version,
        "node_id": record.node_id.to_string(),
        "created_at_ms": record.created_at_ms,
        "updated_at_ms": record.updated_at_ms,
        "expires_at_ms": record.expires_at_ms,
        "superseded_by": record.superseded_by,
        "superseded_at_ms": record.superseded_at_ms,
        "metadata": meta_obj,
        "vector_dim": record.vector.as_ref().map(|v| v.len()),
        // v2 (VER-06) — mirrors `cli_handlers::export_md::Frontmatter`.
        "valid_at_ms": record.valid_at_ms,
        "invalid_at_ms": record.invalid_at_ms,
        "confidence_class": record.confidence_class.as_wire_str(),
        "confidence": record.confidence,
        "last_validated_at_ms": record.last_validated_at_ms,
        "derived_from": record.derived_from,
        "quarantined_at_ms": record.quarantined_at_ms,
        "quarantine_reason": record.quarantine_reason,
        "quarantined_by": record.quarantined_by,
        "quarantine_review_due_ms": record.quarantine_review_due_ms,
    });
    let mut out = String::new();
    out.push_str("---\n");
    out.push_str(&serde_json::to_string(&fm).unwrap_or_else(|_| "{}".into()));
    out.push_str("\n---\n\n");
    out.push_str(&record.payload);
    if !record.payload.ends_with('\n') {
        out.push('\n');
    }
    // Informational related block — mirrors `cli_handlers::export_md`.
    let mut links: Vec<String> = Vec::new();
    let mut push = |target: &str| {
        let link = format!("[[{}/{}]]", record.namespace, target);
        if !links.contains(&link) {
            links.push(link);
        }
    };
    if let Some(next) = record.superseded_by.as_deref() {
        push(next);
    }
    for parent in &record.derived_from {
        push(parent);
    }
    if !links.is_empty() {
        out.push_str("\n<!-- vanta:links -->\n\n## Related\n\n");
        for link in &links {
            out.push_str("- ");
            out.push_str(link);
            out.push('\n');
        }
    }
    out
}

/// Plain JSON rendering (no tagged wrappers) of one metadata value, for the
/// Markdown frontmatter `test_render_md` mirrors. EGO-10: composites recurse.
fn value_to_plain_json(v: &vantadb::sdk::Value) -> serde_json::Value {
    use vantadb::sdk::Value;
    match v {
        Value::Null => serde_json::Value::Null,
        Value::Bool(b) => serde_json::Value::Bool(*b),
        Value::Int(i) => serde_json::Value::from(*i),
        Value::Float(f) => serde_json::Number::from_f64(*f)
            .map(serde_json::Value::Number)
            .unwrap_or(serde_json::Value::Null),
        Value::String(s) => serde_json::Value::String(s.clone()),
        Value::DateTime(dt) => serde_json::Value::String(vantadb::sdk::tsfmt::to_rfc3339(*dt)),
        Value::ListString(xs) => serde_json::Value::from(xs.clone()),
        Value::ListInt(xs) => serde_json::Value::from(xs.clone()),
        Value::ListFloat(xs) => serde_json::Value::from(xs.clone()),
        Value::ListBool(xs) => serde_json::Value::from(xs.clone()),
        Value::ListDateTime(xs) => serde_json::Value::from(
            xs.iter()
                .map(|dt| vantadb::sdk::tsfmt::to_rfc3339(*dt))
                .collect::<Vec<_>>(),
        ),
        Value::Map(map) => serde_json::Value::Object(
            map.iter()
                .map(|(k, v)| (k.clone(), value_to_plain_json(v)))
                .collect(),
        ),
        Value::Array(items) => {
            serde_json::Value::Array(items.iter().map(value_to_plain_json).collect())
        }
        // #[non_exhaustive]: a future variant renders as null here until this
        // match is extended (test helper only, never on a data path).
        _ => serde_json::Value::Null,
    }
}

/// Deterministic 64-bit content hash (same pattern as the skill sink).
fn content_hash(content: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    content.hash(&mut hasher);
    hasher.finish()
}

fn apply_skill(
    db: &Embedded,
    scope: &str,
    skill: &SeedSkill,
    now: u64,
    counts: &mut SeedCounts,
) -> Result<(), SeedError> {
    let ns = skills_namespace(scope);
    let key = sanitize_key(&skill.name);
    let hash = content_hash(&skill.content);

    let existing_hash = match db.get(&ns, &key)? {
        Some(record) => {
            let existing: StoredSkill = serde_json::from_str(&record.payload)?;
            Some(existing.content_hash)
        }
        None => None,
    };
    if existing_hash == Some(hash) {
        counts.unchanged += 1; // identical content → skip
        return Ok(());
    }

    let stored = StoredSkill {
        name: skill.name.clone(),
        description: skill.description.clone(),
        content: skill.content.clone(),
        content_hash: hash,
        updated_at_ms: now,
    };
    let mut metadata = MemoryMetadata::new();
    metadata.insert("kind".into(), vantadb::sdk::Value::String("skill".into()));
    metadata.insert(
        "name".into(),
        vantadb::sdk::Value::String(stored.name.clone()),
    );
    // proof-of-write §4.2: seed declares instruction provenance with the
    // built-in origin.
    metadata.insert(
        vantadb::admission::CONTENT_KIND_KEY.to_string(),
        vantadb::sdk::Value::String("instruction".to_string()),
    );
    metadata.insert(
        vantadb::admission::ORIGIN_KEY.to_string(),
        vantadb::sdk::Value::String("vanta-memory:seed".to_string()),
    );
    db.put(MemoryInput {
        namespace: ns,
        key,
        payload: serde_json::to_string(&stored)?,
        metadata,
        vector: None,
        sparse_vector: None,
        ttl_ms: None,
        ..Default::default()
    })?;
    if existing_hash.is_some() {
        counts.updated += 1;
    } else {
        counts.created += 1;
    }
    Ok(())
}

fn apply_persona(
    db: &Embedded,
    persona: &SeedPersona,
    now: u64,
    counts: &mut SeedCounts,
) -> Result<(), SeedError> {
    let existing = get_persona(db, &persona.session_key)?;
    if existing.as_ref().map(|p| p.content.as_str()) == Some(persona.content.as_str()) {
        counts.unchanged += 1; // identical persona → skip
        return Ok(());
    }

    // Mode reflects what happened: fresh seed = First, overwrite = Incremental.
    let record = PersonaRecord {
        content: persona.content.clone(),
        mode: if existing.is_some() {
            crate::core::abstractions::PersonaMode::Incremental
        } else {
            crate::core::abstractions::PersonaMode::First
        },
        generated_at_ms: now,
        generated_at: epoch_ms_to_rfc3339(now),
        scene_versions: None,
        source_episode_ids: Vec::new(),
        source_scene_names: Vec::new(),
    };
    let mut metadata = MemoryMetadata::new();
    metadata.insert("kind".into(), vantadb::sdk::Value::String("persona".into()));
    // proof-of-write §4.2: seed declares instruction provenance with the
    // built-in origin.
    metadata.insert(
        vantadb::admission::CONTENT_KIND_KEY.to_string(),
        vantadb::sdk::Value::String("instruction".to_string()),
    );
    metadata.insert(
        vantadb::admission::ORIGIN_KEY.to_string(),
        vantadb::sdk::Value::String("vanta-memory:seed".to_string()),
    );
    db.put(MemoryInput {
        namespace: persona_namespace(&persona.session_key),
        key: sanitize_key(PERSONA_KEY),
        payload: serde_json::to_string(&record)?,
        metadata,
        vector: None,
        sparse_vector: None,
        ttl_ms: None,
        ..Default::default()
    })?;
    if existing.is_some() {
        counts.updated += 1;
    } else {
        counts.created += 1;
    }
    Ok(())
}
