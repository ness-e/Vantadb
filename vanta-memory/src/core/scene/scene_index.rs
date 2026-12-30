//! Scene index by session — LLM-free (MEM-12, F4).
//!
//! The L2 anchor: read/write the current scene of a session WITHOUT an LLM
//! call (Principio 4). Persistence goes through the VantaDB SDK (Principio
//! 2): blocks live under the `scene/<session>` namespace, key = sanitized
//! scene name, payload = the serialized [`SceneBlock`].
//!
//! There is no denormalized `scene_index.json`: the records ARE the source
//! of truth and [`list_scenes`] derives the index entries by listing (avoids
//! the Vanta memory engine write-sync bug, `scene-index.ts:63-84`).
//!
//! Semantics (documented in `core::abstractions::SceneMeta`): CREATE sets
//! `heat = 1`, UPDATE bumps `heat = old + 1` and refreshes `updated` while
//! preserving `created`. The MERGE branch (`heat = sum + 1`) belongs to the
//! L2 strategy (MEM-14).
//!
//! Source: `docs/api/VANTA_MEMORY.md02-scene-persona.md` §53 (Vanta memory engine
//! `scene-index.ts`).

use thiserror::Error;

use crate::core::abstractions::{SceneIndexEntry, SceneMeta};
use crate::core::conversation::{now_ms, sanitize_component, sanitize_key};
use crate::core::prompts::l1_extraction::epoch_ms_to_rfc3339;
use crate::core::scene::scene_format::{SceneBlock, SOFT_DELETE_MARKER};

/// Errors from the LLM-free scene index.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum SceneError {
    /// Underlying VantaDB storage error.
    #[error("vantadb: {0}")]
    Vanta(#[from] vantadb::error::Error),
    /// Scene block failed to (de)serialize.
    #[error("scene record: {0}")]
    Serde(#[from] serde_json::Error),
}

/// `scene/<sanitized-session>` — persisted scene block records namespace.
pub fn scene_namespace(session_key: &str) -> String {
    format!("scene/{}", sanitize_component(session_key, 128, false))
}

/// Create or update the scene block of a session (the L2 anchor).
///
/// CREATE: `created = updated = now`, `heat = 1`. UPDATE: `created`
/// preserved, `updated = now`, `heat = old + 1`. Returns the written block.
pub fn upsert_scene(
    db: &vantadb::sdk::Embedded,
    session_key: &str,
    scene_name: &str,
    summary: &str,
    content: &str,
) -> Result<SceneBlock, SceneError> {
    upsert_scene_with_sources(db, session_key, scene_name, summary, content, Vec::new())
}

/// Create or update the scene block with explicit L1 provenance source episode IDs (TEC-15).
pub fn upsert_scene_with_sources(
    db: &vantadb::sdk::Embedded,
    session_key: &str,
    scene_name: &str,
    summary: &str,
    content: &str,
    mut source_episode_ids: Vec<String>,
) -> Result<SceneBlock, SceneError> {
    let now = epoch_ms_to_rfc3339(now_ms());
    let existing = get_scene(db, session_key, scene_name)?;
    let (created, heat, existing_sources) = match existing {
        Some(block) => (
            block.meta.created,
            block.meta.heat + 1,
            block.source_episode_ids,
        ),
        None => (now.clone(), 1, Vec::new()),
    };
    for id in existing_sources {
        if !source_episode_ids.contains(&id) {
            source_episode_ids.push(id);
        }
    }
    source_episode_ids.sort();
    source_episode_ids.dedup();

    let meta = SceneMeta {
        created,
        updated: now,
        summary: summary.to_string(),
        heat,
        source_episode_ids: source_episode_ids.clone(),
    };
    let block = SceneBlock {
        scene_name: scene_name.to_string(),
        meta,
        content: content.to_string(),
        deleted: false,
        source_episode_ids,
    };
    write_scene_block(db, session_key, &block)?;
    Ok(block)
}

/// Mark a scene block as soft-deleted (MEM-14): sets `deleted: true` and
/// replaces the content with [`SOFT_DELETE_MARKER`],
/// preserving the META contract (`created`/`updated`/`summary`/`heat` — parity
/// with the Vanta memory engine cleanup that never touches META).
///
/// Idempotent: a missing scene returns `Ok(None)`; an already-deleted scene
/// returns the existing block unchanged. Returns the written block on success.
pub fn soft_delete_scene(
    db: &vantadb::sdk::Embedded,
    session_key: &str,
    scene_name: &str,
) -> Result<Option<SceneBlock>, SceneError> {
    let Some(mut block) = get_scene(db, session_key, scene_name)? else {
        return Ok(None);
    };
    if block.deleted {
        return Ok(Some(block));
    }
    block.deleted = true;
    block.content = SOFT_DELETE_MARKER.to_string();
    write_scene_block(db, session_key, &block)?;
    Ok(Some(block))
}

/// Read a scene block by name, if present.
pub fn get_scene(
    db: &vantadb::sdk::Embedded,
    session_key: &str,
    scene_name: &str,
) -> Result<Option<SceneBlock>, SceneError> {
    let ns = scene_namespace(session_key);
    let key = sanitize_key(scene_name);
    match db.get(&ns, &key)? {
        Some(record) => Ok(Some(serde_json::from_str(&record.payload)?)),
        None => Ok(None),
    }
}

/// List the scene index entries of a session, ordered for navigation
/// (heat descending, then `updated` descending). Soft-deleted scenes are
/// excluded (MEM-14); recover them via [`get_scene`].
pub fn list_scenes(
    db: &vantadb::sdk::Embedded,
    session_key: &str,
) -> Result<Vec<SceneIndexEntry>, SceneError> {
    let blocks = read_blocks(db, session_key)?;
    let mut entries: Vec<SceneIndexEntry> = blocks
        .iter()
        .filter(|b| !b.is_deleted())
        .map(SceneBlock::index_entry)
        .collect();
    entries.sort_by(|a, b| b.heat.cmp(&a.heat).then_with(|| b.updated.cmp(&a.updated)));
    Ok(entries)
}

/// The current (most recently updated) scene block of a session, if any.
/// Soft-deleted scenes are excluded (MEM-14).
///
/// Compares `updated` lexicographically: every timestamp comes from
/// [`epoch_ms_to_rfc3339`] with a fixed-width format, so string order equals
/// chronological order. Ties are broken by `heat` descending.
pub fn current_scene(
    db: &vantadb::sdk::Embedded,
    session_key: &str,
) -> Result<Option<SceneBlock>, SceneError> {
    let blocks = read_blocks(db, session_key)?;
    Ok(blocks
        .into_iter()
        .filter(|b| !b.is_deleted())
        .max_by(|a, b| {
            a.meta
                .updated
                .cmp(&b.meta.updated)
                .then_with(|| a.meta.heat.cmp(&b.meta.heat))
        }))
}

// ── helpers ──

/// Write a scene block exactly as given (payload = serialized block).
///
/// Public because the L2 strategy (MEM-14) needs exact-write for the MERGE
/// branch — `upsert_scene` cannot express `heat = sum + 1`. All other callers
/// go through [`upsert_scene`] (CREATE/UPDATE heat semantics) or
/// [`soft_delete_scene`].
pub fn write_scene_block(
    db: &vantadb::sdk::Embedded,
    session_key: &str,
    block: &SceneBlock,
) -> Result<(), SceneError> {
    use vantadb::sdk::{MemoryInput, MemoryMetadata};

    let ns = scene_namespace(session_key);
    let key = sanitize_key(&block.scene_name);
    // ADR-0066: the lineage endpoints are memory record nodes. The scene's own
    // node id is `memory_node_id(ns, key)` — the address `put` assigns below —
    // so it is computed before `ns`/`key` move into `MemoryInput`.
    let scene_node_id = vantadb::sdk::memory_node_id(&ns, &key);
    let payload = serde_json::to_string(block)?;
    let mut meta = MemoryMetadata::new();
    meta.insert("ai_generated".into(), vantadb::sdk::Value::Bool(true));
    meta.insert(
        "synthesizer_model".into(),
        vantadb::sdk::Value::String("scene_extractor".into()),
    );
    meta.insert("confidence_score".into(), vantadb::sdk::Value::Float(1.0));
    use sha2::Digest;
    let hash = format!("{:x}", sha2::Sha256::digest(block.content.as_bytes()));
    meta.insert("prompt_hash".into(), vantadb::sdk::Value::String(hash));
    if !block.source_episode_ids.is_empty() {
        meta.insert(
            "source_episode_ids".into(),
            vantadb::sdk::Value::ListString(block.source_episode_ids.clone()),
        );
        meta.insert(
            "derived_from".into(),
            vantadb::sdk::Value::ListString(block.source_episode_ids.clone()),
        );
    }
    // proof-of-write §4.2: scenes declare plain-content provenance.
    meta.insert(
        vantadb::admission::CONTENT_KIND_KEY.to_string(),
        vantadb::sdk::Value::String("content".to_string()),
    );
    db.put(MemoryInput {
        namespace: ns,
        key: key.clone(),
        payload,
        metadata: meta,
        vector: None,
        sparse_vector: None,
        ttl_ms: None,
        ..Default::default()
    })?;

    // Lineage: `derived_from` edges scene → episode (TEC-15, ADR-0066). The
    // parent ids are L1 record ids, so they live in the session's `l1/`
    // namespace and are addressed with the same `sanitize_key` the L1 writer
    // used for their key. The edge goes **after** the `put`: `insert_one_internal`
    // reconciles `derived_from` against the node field and would drop it.
    let now_ms = crate::core::conversation::now_ms();
    let l1_ns = crate::core::record::l1_reader::l1_namespace(session_key);
    for ep_id in &block.source_episode_ids {
        let ep_node_id = vantadb::sdk::memory_node_id(&l1_ns, &sanitize_key(ep_id));
        crate::core::ontology::ensure_lineage_edge(
            db,
            scene_node_id,
            ep_node_id,
            "derived_from",
            now_ms,
        );
    }
    Ok(())
}

/// Read every scene block of a session (paged via list, tolerant of
/// individual corrupt records — same pattern as `l1_reader::read_session_records`).
///
/// `pub(crate)`: the gateway query handler (MEM-21) needs full blocks
/// (content) which the index entries do not carry.
pub(crate) fn read_blocks(
    db: &vantadb::sdk::Embedded,
    session_key: &str,
) -> Result<Vec<SceneBlock>, SceneError> {
    use vantadb::sdk::{MemoryListOptions, MemoryListPage};

    let ns = scene_namespace(session_key);
    let mut blocks = Vec::new();
    let mut cursor: Option<usize> = None;

    loop {
        let options = MemoryListOptions {
            limit: 1000,
            cursor,
            ..Default::default()
        };
        let page: MemoryListPage = db.list(&ns, options)?;
        for record in page.records {
            if let Ok(block) = serde_json::from_str::<SceneBlock>(&record.payload) {
                blocks.push(block);
            } else {
                tracing::debug!(key = %record.key, "scene record failed to deserialize; skipped");
            }
        }
        match page.next_cursor {
            Some(next) => cursor = Some(next),
            None => break,
        }
    }

    Ok(blocks)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::abstractions::SceneSegment;
    use vantadb::config::Config;
    use vantadb::storage::BackendKind;

    fn open_db() -> vantadb::sdk::Embedded {
        let config = Config {
            backend_kind: BackendKind::InMemory,
            read_only: false,
            ..Config::default()
        };
        vantadb::sdk::Embedded::open_with_config(config).expect("open in-memory db")
    }

    #[test]
    fn namespace_is_scene_prefixed_and_sanitized() {
        assert_eq!(scene_namespace("sess-1"), "scene/sess-1");
        // sanitize_component replaces non-safe chars with '_'.
        assert_eq!(scene_namespace("sess/../1"), "scene/sess_.._1");
    }

    #[test]
    fn error_wraps_vanta_error() {
        let err = SceneError::Vanta(vantadb::error::Error::InvalidInput("x".into()));
        assert!(err.to_string().contains("vantadb:"));
    }

    #[test]
    fn scene_name_flows_from_l1_segment() {
        // The L1 wire (SceneSegment.scene_name) feeds SceneBlock directly.
        let segment = SceneSegment {
            scene_name: "2024-08-01-22-10".into(),
            message_ids: vec![],
            memories: vec![],
        };
        let block = SceneBlock::new(
            segment.scene_name,
            SceneMeta {
                created: "2024-08-01T22:10:00.000Z".into(),
                updated: "2024-08-01T22:10:00.000Z".into(),
                summary: "s".into(),
                heat: 1,
                source_episode_ids: vec![],
            },
            "",
        );
        assert_eq!(block.scene_name, "2024-08-01-22-10");
    }

    #[test]
    fn soft_delete_marks_and_preserves_meta() {
        let db = open_db();
        let block = upsert_scene(&db, "sess-1", "scene-a", "summary", "content").expect("create");
        let created = block.meta.created.clone();
        let heat = block.meta.heat;

        let deleted = soft_delete_scene(&db, "sess-1", "scene-a")
            .expect("soft delete")
            .expect("exists");
        assert!(deleted.is_deleted());
        assert_eq!(deleted.content, SOFT_DELETE_MARKER);
        assert_eq!(deleted.meta.created, created, "created preserved");
        assert_eq!(deleted.meta.heat, heat, "heat preserved");
    }

    #[test]
    fn soft_delete_missing_returns_none() {
        let db = open_db();
        let result = soft_delete_scene(&db, "sess-1", "ghost").expect("no error");
        assert!(result.is_none());
    }

    #[test]
    fn soft_delete_is_idempotent() {
        let db = open_db();
        upsert_scene(&db, "sess-1", "scene-a", "s", "c").expect("create");
        soft_delete_scene(&db, "sess-1", "scene-a").expect("first delete");
        let again = soft_delete_scene(&db, "sess-1", "scene-a")
            .expect("second delete")
            .expect("exists");
        assert!(again.is_deleted());
    }

    #[test]
    fn list_and_current_exclude_deleted_but_get_recovers() {
        let db = open_db();
        upsert_scene(&db, "sess-1", "scene-live", "s", "c").expect("create live");
        upsert_scene(&db, "sess-1", "scene-dead", "s", "c").expect("create dead");
        soft_delete_scene(&db, "sess-1", "scene-dead").expect("delete");

        let names: Vec<String> = list_scenes(&db, "sess-1")
            .expect("list")
            .iter()
            .map(|e| e.filename.clone())
            .collect();
        assert_eq!(
            names,
            vec!["scene-live"],
            "deleted excluded from list: {names:?}"
        );

        let current = current_scene(&db, "sess-1")
            .expect("current")
            .expect("live exists");
        assert_eq!(
            current.scene_name, "scene-live",
            "deleted excluded from current"
        );

        let recovered = get_scene(&db, "sess-1", "scene-dead")
            .expect("get")
            .expect("recover");
        assert!(recovered.is_deleted(), "get_scene returns deleted blocks");
    }

    #[test]
    fn upsert_resurrects_deleted_scene() {
        let db = open_db();
        upsert_scene(&db, "sess-1", "scene-a", "old", "old content").expect("create");
        soft_delete_scene(&db, "sess-1", "scene-a").expect("delete");

        let revived = upsert_scene(&db, "sess-1", "scene-a", "new", "new content").expect("upsert");
        assert!(!revived.is_deleted(), "upsert writes a live block");
        assert_eq!(revived.content, "new content");
        assert_eq!(revived.meta.heat, 2, "heat bumps from old+1 (old was 1)");
    }
}
