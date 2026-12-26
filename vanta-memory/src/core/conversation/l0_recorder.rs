//! L0 conversation capture — LLM-free, idempotent, persisted in VantaDB.
//!
//! L0 stores raw conversation turns as stable-key records under the
//! `l0/<session>` namespace (SDK `put`/`get`/`list`), with a persistent
//! cursor in the separate `l0_cursor/<session>` namespace. The cursor holds
//! `{"after_timestamp_ms": u64}` so replaying the same turn never duplicates
//! records (MEM-09 contract, D19).
//!
//! FIND-745 adds a third namespace, `l0_consolidated/<session>`: the **durable
//! consolidation marker**. It is the same `__cursor` shape as the capture
//! cursor, but it records what L1 already extracted (write-after-pass, never
//! before), which is what lets a restarted host re-enqueue only the turns that
//! no pass ever reached. See [`L0Recorder::mark_consolidated`].
//!
//! The recorder is deliberately LLM-free (Principle 4): it never blocks and
//! never loses data regardless of LLM availability.

use std::collections::BTreeSet;
use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use vantadb::error::Error;
use vantadb::sdk::{
    Embedded, MemoryInput, MemoryListOptions, MemoryListPage, MemoryMetadata, MemoryRecord, Value,
};

/// Conversational role of an L0 message. Serde snake_case keeps the wire
/// format host-neutral (`"user"`, `"assistant"`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum L0Role {
    User,
    Assistant,
}

impl FromStr for L0Role {
    type Err = L0Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "user" => Ok(L0Role::User),
            "assistant" => Ok(L0Role::Assistant),
            other => Err(L0Error::InvalidRole(other.to_string())),
        }
    }
}

impl fmt::Display for L0Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            L0Role::User => write!(f, "user"),
            L0Role::Assistant => write!(f, "assistant"),
        }
    }
}

/// A single captured L0 message.
///
/// `id` is the stable key used for SDK upsert idempotency. When `None`, the
/// recorder derives a stable `t{timestamp_ms}_{index}_{fnv}` key from the
/// message position plus an FNV-1a hash of role+content (see `derived_key`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct L0Message {
    pub id: Option<String>,
    pub role: L0Role,
    pub content: String,
    pub timestamp_ms: u64,
}

/// One capture unit: the messages of a single conversation turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct L0Capture {
    pub session_id: String,
    pub messages: Vec<L0Message>,
}

/// A code reference attached to one captured message (FIND-1087): what the
/// message is about in the indexed source tree. The core linker resolves it
/// against the code namespace and creates the `about` edge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct L0CodeRef {
    /// Repository-relative path, `/`-separated.
    pub path: String,
    /// Symbol name inside the file; `None` links the file record itself.
    pub symbol: Option<String>,
}

/// Options of one capture pass (FIND-1087).
///
/// [`Default`] is the historical behaviour: no code references are declared
/// and no code index is consulted.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct L0CaptureOptions {
    /// Cursor floor when no persisted cursor exists yet (the second argument
    /// of [`L0Recorder::record_turn`]).
    pub plugin_start_timestamp_ms: Option<u64>,
    /// Code reference per message, index-aligned with
    /// [`L0Capture::messages`]. Shorter than the message list is fine
    /// (missing = none); longer is ignored. A reference is declared only when
    /// its path is non-empty.
    pub code_refs: Vec<Option<L0CodeRef>>,
    /// Namespace of the code index (`file:`/`sym:` records). When set, each
    /// recorded message that declared a reference is linked through
    /// [`Embedded::link_memory_to_code`]; a link failure is logged and never
    /// fails the capture (the metadata is the canonical declaration).
    pub code_namespace: Option<String>,
}

/// Outcome of a capture attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct L0CaptureResult {
    /// Messages that were actually persisted (post cursor-filter + dedup).
    pub recorded: Vec<L0Message>,
    pub recorded_count: usize,
    /// New cursor value (max recorded timestamp, or the previous cursor).
    pub cursor_ms: u64,
}

/// Errors surfaced by the L0 recorder. Wraps the SDK error so callers only
/// depend on one error type for the whole L0/L1 surface.
#[derive(Debug, Error)]
pub enum L0Error {
    #[error("vantadb: {0}")]
    Vanta(#[from] Error),
    #[error("invalid L0 role: {0}")]
    InvalidRole(String),
    #[error("malformed cursor payload: {0}")]
    Cursor(#[from] serde_json::Error),
}

/// Stable derived L0 key: `t{timestamp_ms}_{index}_{fnv}` where `fnv` is the
/// FNV-1a-64 hex of `role\0content`. Identical input always yields the same
/// key — in any thread, in any call — so concurrent same-ms captures never
/// overwrite each other (distinct content → distinct keys) while exact
/// redeliveries stay idempotent (same key → upsert + cursor skip).
fn derived_key(timestamp_ms: u64, index: usize, role: &str, content: &str) -> String {
    format!("t{timestamp_ms}_{index}_{}", fnv1a_hex(role, content))
}

/// FNV-1a 64-bit, hex-encoded. Deterministic across runs (unlike SipHash),
/// so derived keys double as restart-stable idempotency keys. Not
/// cryptographic — keys are identifiers, never secrets.
fn fnv1a_hex(role: &str, content: &str) -> String {
    const OFFSET: u64 = 0xcbf29ce484222325;
    const PRIME: u64 = 0x100000001b3;
    let mut hash = OFFSET;
    for byte in role
        .bytes()
        .chain(std::iter::once(0))
        .chain(content.bytes())
    {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(PRIME);
    }
    format!("{hash:016x}")
}

/// Outcome of the same-millisecond tie-break: either the message is a
/// replay (`Skip`) or it is new and persists under the returned key.
enum TieBreak {
    Skip,
    Accept(String),
}

/// Metadata keys used on L0 records (none use the reserved `__vanta_` prefix).
const META_ROLE: &str = "role";
const META_SESSION: &str = "session_id";
const META_TS: &str = "timestamp_ms";
const META_RECORDED_AT: &str = "recorded_at";
const META_IS_TRIVIAL_NOISE: &str = "is_trivial_noise";
/// Code-reference keys (FIND-1087), mirrored from the core linker contract.
/// Duplicated on purpose (the core constants are not exported); drift is
/// caught by the capture test, which links through the core API.
const META_CODE_PATH: &str = "code_path";
const META_CODE_SYMBOL: &str = "code_symbol";

/// Compute Shannon entropy of a text fragment based on character frequency (NOT-04).
pub fn calculate_entropy(text: &str) -> f64 {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return 0.0;
    }
    let mut counts = std::collections::HashMap::new();
    let mut total = 0usize;
    for ch in trimmed.chars() {
        *counts.entry(ch).or_insert(0usize) += 1;
        total += 1;
    }
    let total_f = total as f64;
    let mut entropy = 0.0;
    for count in counts.values() {
        let p = (*count as f64) / total_f;
        entropy -= p * p.log2();
    }
    entropy
}

/// Detect whether text contains recognizable entities (numbers, capitalized proper nouns, symbols) (NOT-04).
pub fn has_entities(text: &str) -> bool {
    let trimmed = text.trim();
    // Numbers/digits indicate entities or data (dates, amounts, ids)
    if trimmed.chars().any(|c| c.is_ascii_digit()) {
        return true;
    }
    // Symbols like @, #, $, %, /, :, etc.
    if trimmed
        .chars()
        .any(|c| matches!(c, '@' | '#' | '$' | '%' | '/' | ':' | '=' | '<' | '>'))
    {
        return true;
    }
    // Words starting with uppercase inside the phrase (proper nouns)
    let words: Vec<&str> = trimmed.split_whitespace().collect();
    if words.len() > 1
        && words[1..]
            .iter()
            .any(|w| w.chars().next().is_some_and(|c| c.is_uppercase()))
    {
        return true;
    }
    false
}

/// Minimum significant length, in characters, for a message to stay
/// indexable (NOT-04). Shorter messages are still kept in L0; this only gates
/// what L1 extraction and vector indexing see.
const MIN_SIGNIFICANT_CHARS: usize = 15;

/// Shannon entropy (bits per character) under which a short message counts as
/// conversational noise (NOT-04). Calibrated against the labeled corpus of the
/// pruning benchmark: raising it starts pruning useful short instructions.
/// See `docs/dev/research/not-04-pruning.md`.
const ENTROPY_THRESHOLD: f64 = 2.5;

/// Evaluate whether an L0 message is trivial noise that should be kept in volatile L0 buffer
/// without being indexed into HNSW L1 (NOT-04).
///
/// If message length is < [`MIN_SIGNIFICANT_CHARS`] characters and has no entities
/// (e.g. "ok", "gracias", "vale", "bien", "thanks"), it returns `true`.
pub fn is_trivial_noise(text: &str) -> bool {
    is_trivial_noise_with(text, MIN_SIGNIFICANT_CHARS, ENTROPY_THRESHOLD)
}

/// Parameterized core of [`is_trivial_noise`]: the pruning benchmark sweeps
/// `min_chars`/`max_entropy` to justify the shipped constants. The length gate
/// returns early, so the entropy check only ever sees text shorter than `min_chars`.
fn is_trivial_noise_with(text: &str, min_chars: usize, max_entropy: f64) -> bool {
    let trimmed = text.trim();
    // Count characters, not `len()` (UTF-8 bytes): with bytes, CJK/emoji/
    // accented noise crosses the threshold with a handful of characters and is
    // never pruned (NOT-04 bug).
    if trimmed.chars().count() >= min_chars {
        return false;
    }
    if has_entities(trimmed) {
        return false;
    }
    // Check known trivial conversational fillers
    let lower = trimmed.to_lowercase();
    let clean = lower.trim_matches(|c: char| c.is_ascii_punctuation());
    matches!(
        clean,
        "" | "ok"
            | "okay"
            | "k"
            | "gracias"
            | "muchas gracias"
            | "vale"
            | "bien"
            | "si"
            | "sí"
            | "no"
            | "yes"
            | "yeah"
            | "yep"
            | "nope"
            | "thanks"
            | "thx"
            | "ty"
            | "de nada"
            | "perfecto"
            | "entendido"
            | "hola"
            | "hello"
            | "hi"
            | "bye"
            | "adiós"
            | "adios"
    ) || calculate_entropy(trimmed) < max_entropy
}

/// Cursor record key and namespace prefix.
const CURSOR_KEY: &str = "__cursor";

/// `l0/<session>` — message records.
pub(crate) const L0_NAMESPACE_PREFIX: &str = "l0/";
/// `l0_cursor/<session>` — capture cursor (what has been recorded).
pub(crate) const CAPTURE_CURSOR_NAMESPACE_PREFIX: &str = "l0_cursor/";
/// `l0_consolidated/<session>` — consolidation marker (FIND-745): what L1 has
/// already extracted. Separate from the capture cursor on purpose — "recorded"
/// and "extracted" advance at different times and by different actors.
pub(crate) const CONSOLIDATED_NAMESPACE_PREFIX: &str = "l0_consolidated/";

/// Character set allowed in VantaDB namespaces: `[A-Za-z0-9._/-]`, ≤128 bytes.
pub(crate) fn sanitize_component(s: &str, max_bytes: usize, allow_slash: bool) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        if out.len() + ch.len_utf8() > max_bytes {
            break;
        }
        let keep = ch.is_ascii_alphanumeric()
            || ch == '.'
            || ch == '_'
            || ch == '-'
            || (allow_slash && ch == '/');
        out.push(if keep { ch } else { '_' });
    }
    out
}

/// Message keys use the same safe set minus `/` (namespace separator).
pub(crate) fn sanitize_key(s: &str) -> String {
    sanitize_component(s, 512, false)
}

/// Persistent L0 recorder over the VantaDB SDK. Owns the [`Embedded`]
/// handle; the host must keep the recorder alive for the DB lifetime.
///
/// ## Single-writer cursor contract (FIND-1166)
///
/// Both persisted cursors — the capture cursor (`l0_cursor/<session>/__cursor`)
/// and the consolidation marker (`l0_consolidated/<session>/__cursor`) — assume
/// a **single writer per session** as their strict concurrency precondition:
///
/// - Consolidation passes satisfy this via the worker's per-session lock
///   (`pipeline_lock:<session_id>`, `services/pipeline_worker.rs:292-309,352-353`).
/// - Capture callers should likewise serialize writes per session. Note the
///   existing exception: `services/conversation_hook.rs::HttpCaptureBridge::trigger`
///   runs without `pipeline_lock:<session_id>`; same-ms message content is
///   preserved via `derived_key` + `tie_break`, and both `write_cursor` and
///   `mark_consolidated` perform a defensive monotonic read-compare-write so an
///   out-of-order call does not rewind the cursor. That guard is **not**
///   atomic/lock-free (a narrow TOCTOU window remains between read and put
///   without an external session lock); a race can at worst rewind a cursor and
///   trigger replay/dedup work, never lose a captured message.
pub struct L0Recorder {
    db: Embedded,
}

impl L0Recorder {
    /// Open a recorder over an already-open embedded database.
    pub fn new(db: Embedded) -> Self {
        Self { db }
    }

    /// Capture a turn: filter by the persistent cursor, dedup in-batch by id,
    /// upsert each message under `l0/<session>`, then advance the cursor to
    /// the max recorded timestamp.
    ///
    /// Precondition: single writer per session for strict cursor monotonicity
    /// (see [`L0Recorder`] contract; `write_cursor` also skips regressions via
    /// a non-atomic read-compare-write guard).
    ///
    /// `plugin_start_timestamp_ms` is the floor when no cursor exists yet
    /// (avoids dumping the whole session on first capture).
    ///
    /// Equivalent to [`Self::record_turn_with_options`] with default options
    /// (no code references, no code index).
    pub fn record_turn(
        &self,
        capture: &L0Capture,
        plugin_start_timestamp_ms: Option<u64>,
    ) -> Result<L0CaptureResult, L0Error> {
        self.record_turn_with_options(
            capture,
            &L0CaptureOptions {
                plugin_start_timestamp_ms,
                ..L0CaptureOptions::default()
            },
        )
    }

    /// Capture a turn with explicit options (FIND-1087): the historical
    /// behaviour plus an optional code reference per message, persisted in the
    /// record metadata and linked to the code index when a namespace is given.
    ///
    /// The link is derived navigability: a failure to create it is logged and
    /// never fails the capture, because the metadata is the canonical
    /// declaration and the core reconcile can rebuild the edge.
    pub fn record_turn_with_options(
        &self,
        capture: &L0Capture,
        options: &L0CaptureOptions,
    ) -> Result<L0CaptureResult, L0Error> {
        let session_ns = l0_namespace(&capture.session_id);
        let cursor_ns = cursor_namespace(&capture.session_id);

        let persisted_cursor = self.read_cursor(&cursor_ns)?;
        let cursor_ms = persisted_cursor.unwrap_or(options.plugin_start_timestamp_ms.unwrap_or(0));

        // Filter: messages older than the cursor are replays. A message AT the
        // cursor is a replay too — except when it is genuinely new (same-ms
        // race: two captures inside one millisecond, e.g. back-to-back
        // `/conversation/add`). The tie-break below tells them apart by
        // stored key+content, so no message is ever lost.
        //
        // The original index travels with each pending message: code
        // references are aligned with `capture.messages`, and filtering
        // reorders the survivors.
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut pending: Vec<(String, &L0Message, usize)> = Vec::new();
        for (idx, msg) in capture.messages.iter().enumerate() {
            if msg.timestamp_ms < cursor_ms {
                continue;
            }
            let base = msg.id.clone().unwrap_or_else(|| {
                derived_key(msg.timestamp_ms, idx, &msg.role.to_string(), &msg.content)
            });
            let base = sanitize_key(&base);
            if msg.timestamp_ms == cursor_ms {
                match self.tie_break(&session_ns, &base, msg, persisted_cursor.is_some())? {
                    TieBreak::Skip => continue,
                    TieBreak::Accept(key) => {
                        if !seen.insert(key.clone()) {
                            continue; // duplicate within the same batch
                        }
                        pending.push((key, msg, idx));
                    }
                }
                continue;
            }
            if !seen.insert(base.clone()) {
                continue; // duplicate within the same batch
            }
            pending.push((base, msg, idx));
        }

        let mut recorded = Vec::with_capacity(pending.len());
        let mut new_cursor = cursor_ms;
        let recorded_at = now_ms();
        for (key, msg, idx) in pending {
            let mut metadata = MemoryMetadata::new();
            let is_noise = is_trivial_noise(&msg.content);
            metadata.insert(META_ROLE.into(), Value::String(msg.role.to_string()));
            metadata.insert(
                META_SESSION.into(),
                Value::String(capture.session_id.clone()),
            );
            metadata.insert(META_TS.into(), Value::Int(msg.timestamp_ms as i64));
            metadata.insert(META_RECORDED_AT.into(), Value::Int(recorded_at as i64));
            metadata.insert(META_IS_TRIVIAL_NOISE.into(), Value::Bool(is_noise));

            // Declared code reference (FIND-1087): canonical in the metadata,
            // index-aligned with the message list.
            let code_ref = options.code_refs.get(idx).and_then(Option::as_ref);
            if let Some(code) = code_ref {
                let path = code.path.trim();
                if !path.is_empty() {
                    metadata.insert(META_CODE_PATH.into(), Value::String(path.to_string()));
                    if let Some(symbol) = code
                        .symbol
                        .as_deref()
                        .map(str::trim)
                        .filter(|symbol| !symbol.is_empty())
                    {
                        metadata.insert(META_CODE_SYMBOL.into(), Value::String(symbol.to_string()));
                    }
                }
            }

            // EU AI Act Art. 50 Provenance Metadata (TEC-12)
            if msg.role == L0Role::Assistant {
                metadata.insert("ai_generated".into(), Value::Bool(true));
                metadata.insert(
                    "synthesizer_model".into(),
                    Value::String("assistant".into()),
                );
                metadata.insert("confidence_score".into(), Value::Float(1.0));
                use sha2::Digest;
                let hash = format!("{:x}", sha2::Sha256::digest(msg.content.as_bytes()));
                metadata.insert("prompt_hash".into(), Value::String(hash));
            } else {
                metadata.insert("ai_generated".into(), Value::Bool(false));
            }

            // MGR-09: L0 raw messages carry no TTL by policy — retention is the
            // capture cursor + the `l0_consolidated/` marker (see
            // `docs/dev/research/MGR-09-retention-policy.md`).
            // proof-of-write §4.2: capture declares plain-content provenance.
            metadata.insert(
                vantadb::admission::CONTENT_KIND_KEY.to_string(),
                Value::String("content".to_string()),
            );
            // The key is cloned only when a link will be attempted: the
            // default capture path pays nothing for the code feature.
            let link_key =
                (code_ref.is_some() && options.code_namespace.is_some()).then(|| key.clone());
            self.db.put(MemoryInput {
                namespace: session_ns.clone(),
                key,
                payload: msg.content.clone(),
                metadata,
                vector: None,
                sparse_vector: None,
                ttl_ms: None,
                ..Default::default()
            })?;

            if let (Some(link_key), Some(code_namespace)) =
                (link_key, options.code_namespace.as_deref())
            {
                if let Err(error) =
                    self.db
                        .link_memory_to_code(&session_ns, &link_key, code_namespace)
                {
                    tracing::warn!(
                        key = %link_key,
                        code_namespace = %code_namespace,
                        %error,
                        "L0 capture: code link failed; the metadata stays canonical and the core reconcile can rebuild it"
                    );
                }
            }

            new_cursor = new_cursor.max(msg.timestamp_ms);
            recorded.push(msg.clone());
        }

        if !recorded.is_empty() {
            self.write_cursor(&cursor_ns, new_cursor)?;
        }

        let recorded_count = recorded.len();
        Ok(L0CaptureResult {
            recorded,
            recorded_count,
            cursor_ms: new_cursor,
        })
    }

    /// Read back all captured messages for a session, oldest first. The
    /// cursor record never appears here (it lives in a separate namespace;
    /// filtering `__cursor` is a defensive belt-and-suspenders).
    pub fn read_messages(&self, session_id: &str) -> Result<Vec<L0Message>, L0Error> {
        let session_ns = l0_namespace(session_id);
        let mut messages = Vec::new();
        let mut cursor: Option<usize> = None;

        loop {
            let options = MemoryListOptions {
                limit: 1000,
                cursor,
                ..Default::default()
            };
            let page: MemoryListPage = self.db.list(&session_ns, options)?;
            for record in page.records {
                if record.key == CURSOR_KEY {
                    continue;
                }
                if let Some(msg) = l0_message_from_record(&record) {
                    messages.push(msg);
                }
            }
            match page.next_cursor {
                Some(next) => cursor = Some(next),
                None => break,
            }
        }

        messages.sort_by_key(|m| m.timestamp_ms);
        Ok(messages)
    }

    /// Read only non-trivial messages suitable for L1 extraction / HNSW indexing (NOT-04).
    ///
    /// Preserves trivial messages ("ok", "gracias") in the L0 persistent buffer, but filters
    /// them out from downstream L1 extraction and vector indexing.
    pub fn read_indexable_messages(&self, session_id: &str) -> Result<Vec<L0Message>, L0Error> {
        let messages = self.read_messages(session_id)?;
        Ok(messages
            .into_iter()
            .filter(|m| !is_trivial_noise(&m.content))
            .collect())
    }

    // ── FIND-745: durable consolidation marker ────────────────────────────

    /// Highest L0 timestamp a successful L1 pass has consolidated for this
    /// session. `None` = no pass ever reached this session.
    pub fn consolidated_ms(&self, session_id: &str) -> Result<Option<u64>, L0Error> {
        match self
            .db
            .get(&consolidated_namespace(session_id), CURSOR_KEY)?
        {
            Some(record) => {
                let value: serde_json::Value = serde_json::from_str(&record.payload)?;
                Ok(value
                    .get("after_timestamp_ms")
                    .and_then(serde_json::Value::as_u64))
            }
            None => Ok(None),
        }
    }

    /// Advance the durable consolidation marker to `up_to_ms`.
    ///
    /// **Call this only after the pass persisted its result** (FIND-745
    /// pre-mortem c): a marker written before consolidation makes the next boot
    /// skip turns that were never extracted — losing them instead of
    /// duplicating them. The read-compare-write is monotonic in practice
    /// because passes are serialized per session (the worker's session lock);
    /// two concurrent writers could at worst rewind it, which duplicates an
    /// extraction — never loses a turn.
    pub fn mark_consolidated(&self, session_id: &str, up_to_ms: u64) -> Result<(), L0Error> {
        if self
            .consolidated_ms(session_id)?
            .is_some_and(|prev| prev >= up_to_ms)
        {
            return Ok(());
        }
        let payload = serde_json::json!({
            "after_timestamp_ms": up_to_ms,
            "at_ms": now_ms(),
        })
        .to_string();
        self.db.put(MemoryInput {
            namespace: consolidated_namespace(session_id),
            key: CURSOR_KEY.into(),
            payload,
            metadata: MemoryMetadata::new(),
            vector: None,
            sparse_vector: None,
            ttl_ms: None,
            ..Default::default()
        })?;
        Ok(())
    }

    /// Read the persisted cursor for a session (if any).
    fn read_cursor(&self, cursor_ns: &str) -> Result<Option<u64>, L0Error> {
        match self.db.get(cursor_ns, CURSOR_KEY)? {
            Some(record) => {
                let value: serde_json::Value = serde_json::from_str(&record.payload)?;
                Ok(value
                    .get("after_timestamp_ms")
                    .and_then(serde_json::Value::as_u64))
            }
            None => Ok(None),
        }
    }

    /// Same-millisecond tie-break (CODEX-132): a message stamped exactly at
    /// the cursor is a replay when its key already stores the same
    /// role+content, and a genuinely new message otherwise. New messages
    /// reuse the free derived key, or probe a `_<n>` sequence suffix on
    /// collision — so back-to-back captures in one millisecond lose nothing.
    /// Runs only when a cursor was already persisted; without one (fresh
    /// session under a plugin-start floor) ties keep the legacy skip.
    fn tie_break(
        &self,
        session_ns: &str,
        base: &str,
        msg: &L0Message,
        cursor_persisted: bool,
    ) -> Result<TieBreak, L0Error> {
        if !cursor_persisted {
            return Ok(TieBreak::Skip);
        }
        match self.db.get(session_ns, base)? {
            None => Ok(TieBreak::Accept(base.to_string())),
            Some(stored) => {
                let same = l0_message_from_record(&stored)
                    .is_some_and(|m| m.role == msg.role && m.content == msg.content);
                if same {
                    return Ok(TieBreak::Skip);
                }
                for n in 1..1000u32 {
                    let candidate = format!("{base}_{n}");
                    if self.db.get(session_ns, &candidate)?.is_none() {
                        return Ok(TieBreak::Accept(candidate));
                    }
                }
                Err(L0Error::Vanta(Error::InvalidInput(format!(
                    "l0 key space exhausted for base {base:?}: 1000 same-ms collisions"
                ))))
            }
        }
    }

    /// Write the capture cursor monotonically.
    ///
    /// Single-writer precondition: callers should serialize per session (e.g.
    /// `pipeline_lock:<session_id>` in `services/pipeline_worker.rs:292-309,352-353`).
    /// The read-compare-write guard matches [`Self::mark_consolidated`]: it
    /// prevents out-of-order/sequential regressions and skips redundant puts on
    /// same-ms tie-break writes, but is not atomic under concurrent writers
    /// without an external lock (a race can at worst rewind the cursor and
    /// cause replay/dedup work, never lose a message).
    fn write_cursor(&self, cursor_ns: &str, after_timestamp_ms: u64) -> Result<(), L0Error> {
        if self
            .read_cursor(cursor_ns)?
            .is_some_and(|prev| prev >= after_timestamp_ms)
        {
            return Ok(());
        }
        let payload = serde_json::json!({ "after_timestamp_ms": after_timestamp_ms }).to_string();
        self.db.put(MemoryInput {
            namespace: cursor_ns.into(),
            key: CURSOR_KEY.into(),
            payload,
            metadata: MemoryMetadata::new(),
            vector: None,
            sparse_vector: None,
            ttl_ms: None,
            ..Default::default()
        })?;
        Ok(())
    }
}

/// `l0/<sanitized-session>` — message records namespace.
fn l0_namespace(session_id: &str) -> String {
    format!(
        "{L0_NAMESPACE_PREFIX}{}",
        sanitize_component(session_id, 128, false)
    )
}

/// `l0_cursor/<sanitized-session>` — cursor records namespace.
fn cursor_namespace(session_id: &str) -> String {
    format!(
        "{CAPTURE_CURSOR_NAMESPACE_PREFIX}{}",
        sanitize_component(session_id, 128, false)
    )
}

/// `l0_consolidated/<sanitized-session>` — consolidation marker namespace.
fn consolidated_namespace(session_id: &str) -> String {
    format!(
        "{CONSOLIDATED_NAMESPACE_PREFIX}{}",
        sanitize_component(session_id, 128, false)
    )
}

/// Rebuild an [`L0Message`] from a stored record. Records missing role or
/// timestamp metadata are skipped (tracing::debug), never fatal.
fn l0_message_from_record(record: &MemoryRecord) -> Option<L0Message> {
    let role_str = match record.metadata.get(META_ROLE)? {
        Value::String(s) => s.clone(),
        _ => {
            tracing::debug!(key = %record.key, "l0 record missing role metadata");
            return None;
        }
    };
    let role = L0Role::from_str(&role_str).ok()?;
    let timestamp_ms = match record.metadata.get(META_TS)? {
        Value::Int(v) => u64::try_from(*v).ok()?,
        _ => {
            tracing::debug!(key = %record.key, "l0 record missing timestamp_ms metadata");
            return None;
        }
    };
    Some(L0Message {
        id: Some(record.key.clone()),
        role,
        content: record.payload.clone(),
        timestamp_ms,
    })
}

/// Current unix-epoch milliseconds; falls back to 0 if the clock is bogus
/// (never panics — a 0 `recorded_at` is a harmless anomaly, not data loss).
///
/// Single clock helper of the crate (FIND-255): `web_time` is `std::time` on
/// native targets and the JS clock on wasm32-unknown-unknown, where
/// `std::time::SystemTime::now` panics.
pub(crate) fn now_ms() -> u64 {
    web_time::SystemTime::now()
        .duration_since(web_time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_trivial_noise_entropy_detection() {
        // Trivial noise without entities: len < 15
        assert!(is_trivial_noise("ok"));
        assert!(is_trivial_noise("gracias"));
        assert!(is_trivial_noise("muchas gracias"));
        assert!(is_trivial_noise("vale"));
        assert!(is_trivial_noise("thanks"));
        assert!(is_trivial_noise("sí"));
        assert!(is_trivial_noise("no"));

        // Non-trivial messages: len >= 15 or contains entities/numbers
        assert!(!is_trivial_noise("ok, let's deploy v2 to production"));
        assert!(!is_trivial_noise("call me at 555-1234")); // has digits
        assert!(!is_trivial_noise("user is Alice")); // proper noun entity
        assert!(!is_trivial_noise("port 8080")); // digits
        assert!(!is_trivial_noise("I prefer dark mode in UI settings")); // len >= 15
    }

    /// NOT-04 regression: the length gate counts characters, not UTF-8 bytes.
    /// Short multi-byte noise (CJK/emoji) used to survive because its byte
    /// length crossed 15 with a handful of characters.
    #[test]
    fn test_trivial_noise_multibyte_counts_chars() {
        // 6 chars / 18 bytes, one distinct char: noise by any reading.
        assert!(is_trivial_noise("谢谢谢谢谢谢"));
        // 6 chars / 18 bytes, two distinct chars.
        assert!(is_trivial_noise("嗯嗯嗯嗯嗯嗯"));
        // 6 chars / 24 bytes, zero entropy.
        assert!(is_trivial_noise("👍👍👍👍👍👍"));
        // Boundary: exactly 15 CJK characters is significant, never pruned.
        assert!(!is_trivial_noise("请帮我把这个文件部署到生产环境"));
        // Accented short ack keeps working (filler list is char-based).
        assert!(is_trivial_noise("sí"));
    }

    /// Labeled corpus for the NOT-04 pruning benchmark: `(message, useful)`.
    /// Labels are intent-based (would a human want this promoted to L1?) and
    /// were fixed before running the classifier, so the metric is not fitted to
    /// the outcome. `useful` entries target the false-negative risks: short
    /// imperatives, accented Spanish, CJK at the length boundary and entity text.
    const PRUNING_CORPUS: &[(&str, bool)] = &[
        // noise: acks, fillers, punctuation, short multi-byte chatter
        ("ok", false),
        ("okay", false),
        ("gracias", false),
        ("vale", false),
        ("sí", false),
        ("no", false),
        ("thanks!", false),
        ("perfecto", false),
        ("entendido", false),
        ("de nada", false),
        ("jaja", false),
        ("...", false),
        ("👍", false),
        ("👍👍👍", false),
        ("好的", false),
        ("谢谢谢谢谢谢", false),
        ("嗯嗯嗯嗯嗯嗯", false),
        ("hmm ok", false),
        ("ok then", false),
        // useful: instructions, entities, code refs, CJK/accents that carry memory
        ("ok, let's deploy v2 to production", true),
        ("call me at 555-1234", true),
        ("user is Alice", true),
        ("port 8080", true),
        ("I prefer dark mode in UI settings", true),
        ("deploy it", true),
        ("fix the bug", true),
        ("run tests", true),
        ("el bug está en l0_recorder.rs", true),
        ("请帮我把这个文件部署到生产环境", true),
        ("¿por qué falla?", true),
        ("HNSW recall dropped 3%", true),
        ("revisá el PR #42", true),
        ("usa el lock del scheduler", true),
        ("把 cursor 改成 chars", true),
        ("why does the cursor skip?", true),
        ("cargo nextest run -p vanta-memory", true),
        ("despliega el servicio a producción", true),
    ];

    /// `(precision, retention)` of the pruning predicate for one threshold
    /// pair: precision = noise pruned / noise total; retention = useful kept /
    /// useful total.
    fn pruning_metrics(min_chars: usize, max_entropy: f64) -> (f64, f64) {
        let (mut noise_total, mut noise_pruned) = (0usize, 0usize);
        let (mut useful_total, mut useful_kept) = (0usize, 0usize);
        for (text, useful) in PRUNING_CORPUS {
            let pruned = is_trivial_noise_with(text, min_chars, max_entropy);
            if *useful {
                useful_total += 1;
                useful_kept += usize::from(!pruned);
            } else {
                noise_total += 1;
                noise_pruned += usize::from(pruned);
            }
        }
        (
            noise_pruned as f64 / noise_total as f64,
            useful_kept as f64 / useful_total as f64,
        )
    }

    /// NOT-04 benchmark: retention/quality of the L0→L1 pruning gate over the
    /// labeled corpus, plus the calibration sweep that justifies `15`/`2.5`.
    /// Run with `--no-capture` to see the table
    /// (`cargo nextest run -p vanta-memory --lib -E 'test(trivial_noise)' --no-capture`).
    #[test]
    fn test_trivial_noise_pruning_benchmark_retention_and_quality() {
        println!("[NOT-04] min_chars entropy precision retention");
        for &min_chars in &[10usize, 15, 20] {
            for &entropy in &[2.0f64, 2.5, 3.0] {
                let (precision, retention) = pruning_metrics(min_chars, entropy);
                println!(
                    "[NOT-04] {min_chars:>9} {entropy:>7.1} {precision:>9.3} {retention:>9.3}"
                );
            }
        }
        let (precision, retention) = pruning_metrics(MIN_SIGNIFICANT_CHARS, ENTROPY_THRESHOLD);
        assert_eq!(
            retention, 1.0,
            "a useful message was pruned (retention {retention})"
        );
        assert!(
            precision >= 0.85,
            "noise pruning precision below 0.85 ({precision})"
        );
    }

    /// NOT-04 wiring: the L0→L1 view (`read_indexable_messages`, consumed by
    /// the pipeline worker and FIND-745's consolidation backfill) prunes noise
    /// while L0 keeps every message durable.
    #[test]
    fn test_trivial_noise_filters_l0_to_l1_indexable_messages() {
        let (db, _dir) = open_embedded();
        let recorder = L0Recorder::new(db);
        recorder
            .record_turn(
                &L0Capture {
                    session_id: "sess-prune".into(),
                    messages: vec![
                        L0Message {
                            id: None,
                            role: L0Role::User,
                            content: "ok".into(),
                            timestamp_ms: 1_000,
                        },
                        L0Message {
                            id: None,
                            role: L0Role::User,
                            content: "谢谢谢谢谢谢".into(),
                            timestamp_ms: 1_001,
                        },
                        L0Message {
                            id: None,
                            role: L0Role::User,
                            content: "port 8080".into(),
                            timestamp_ms: 1_002,
                        },
                        L0Message {
                            id: None,
                            role: L0Role::User,
                            content: "I prefer dark mode in UI settings".into(),
                            timestamp_ms: 1_003,
                        },
                    ],
                },
                None,
            )
            .expect("capture");
        // L0 is the durable buffer: nothing is deleted.
        assert_eq!(recorder.read_messages("sess-prune").expect("l0").len(), 4);
        // Only indexable content reaches L1 extraction.
        let indexable: Vec<String> = recorder
            .read_indexable_messages("sess-prune")
            .expect("l1 view")
            .into_iter()
            .map(|m| m.content)
            .collect();
        assert_eq!(
            indexable,
            ["port 8080", "I prefer dark mode in UI settings"]
        );
    }

    // ── code references (FIND-1087) ──

    use std::sync::Arc;
    use vantadb::graph::TraversalDirection;

    /// In-memory-ish embedded db on a temp dir (fjall default backend, as the
    /// consolidation tests do).
    fn open_embedded() -> (Embedded, tempfile::TempDir) {
        let dir = tempfile::tempdir().expect("tempdir");
        let storage = vantadb::storage::StorageEngine::open(dir.path().to_str().expect("utf8"))
            .expect("open");
        (Embedded::from_engine(Arc::new(storage)), dir)
    }

    /// Seed one code-index symbol record the way `vantadb-code` writes it.
    fn seed_symbol(db: &Embedded, rel: &str, kind: &str, name: &str) -> u128 {
        let mut metadata = MemoryMetadata::new();
        metadata.insert("kind".into(), Value::String("symbol".into()));
        metadata.insert("path".into(), Value::String(rel.into()));
        metadata.insert("symbol_kind".into(), Value::String(kind.into()));
        db.put(MemoryInput {
            namespace: "code".into(),
            key: format!("sym:{rel}#{kind}:{name}"),
            payload: format!("{name} source"),
            metadata,
            ..MemoryInput::default()
        })
        .expect("symbol record")
        .node_id
    }

    /// Capture one turn declaring a code reference for its only message.
    fn capture_with_code_ref(
        db: &Embedded,
        session: &str,
        code_namespace: Option<&str>,
    ) -> L0CaptureResult {
        L0Recorder::new(db.clone())
            .record_turn_with_options(
                &L0Capture {
                    session_id: session.into(),
                    messages: vec![L0Message {
                        id: None,
                        role: L0Role::User,
                        content: "the bug is in target".into(),
                        timestamp_ms: 1_000,
                    }],
                },
                &L0CaptureOptions {
                    code_refs: vec![Some(L0CodeRef {
                        path: "src/lib.rs".into(),
                        symbol: Some("target".into()),
                    })],
                    code_namespace: code_namespace.map(str::to_string),
                    ..L0CaptureOptions::default()
                },
            )
            .expect("capture")
    }

    fn first_record(db: &Embedded, session: &str) -> MemoryRecord {
        db.list(&format!("l0/{session}"), MemoryListOptions::default())
            .expect("list")
            .records
            .into_iter()
            .next()
            .expect("captured record")
    }

    /// Acceptance: a captured memory with a code reference is linked to the
    /// symbol, and the navigation works both ways.
    #[test]
    fn captured_code_ref_links_memory_to_symbol_and_bfs_reaches_both_ways() {
        let (db, _dir) = open_embedded();
        let symbol_id = seed_symbol(&db, "src/lib.rs", "fn", "target");

        let result = capture_with_code_ref(&db, "sess-1", Some("code"));
        assert_eq!(result.recorded_count, 1);

        let record = first_record(&db, "sess-1");
        assert_eq!(
            record.metadata.get("code_path"),
            Some(&Value::String("src/lib.rs".into())),
            "the reference is persisted in the record metadata"
        );
        assert_eq!(
            record.metadata.get("code_symbol"),
            Some(&Value::String("target".into()))
        );

        let forward = db
            .graph_bfs(&[record.node_id], 1, TraversalDirection::Forward)
            .expect("bfs forward");
        assert!(forward.contains(&symbol_id), "memory → symbol: {forward:?}");
        let reverse = db
            .graph_bfs(&[symbol_id], 1, TraversalDirection::Reverse)
            .expect("bfs reverse");
        assert!(
            reverse.contains(&record.node_id),
            "symbol → memory: {reverse:?}"
        );
    }

    /// Opt-in: without a code namespace the reference is declared but no edge
    /// is created (no index is consulted).
    #[test]
    fn code_ref_without_code_namespace_declares_metadata_only() {
        let (db, _dir) = open_embedded();
        let symbol_id = seed_symbol(&db, "src/lib.rs", "fn", "target");
        capture_with_code_ref(&db, "sess-2", None);
        let record = first_record(&db, "sess-2");
        assert_eq!(
            record.metadata.get("code_path"),
            Some(&Value::String("src/lib.rs".into()))
        );
        assert!(
            !db.graph_bfs(&[record.node_id], 1, TraversalDirection::Forward)
                .expect("bfs")
                .contains(&symbol_id),
            "no code namespace => no edge"
        );
    }

    /// The historical path is untouched: `record_turn` declares no code
    /// metadata and creates no edge, even when the index has the symbol.
    #[test]
    fn record_turn_without_options_writes_no_code_link() {
        let (db, _dir) = open_embedded();
        let symbol_id = seed_symbol(&db, "src/lib.rs", "fn", "target");
        L0Recorder::new(db.clone())
            .record_turn(
                &L0Capture {
                    session_id: "sess-3".into(),
                    messages: vec![L0Message {
                        id: None,
                        role: L0Role::User,
                        content: "target".into(),
                        timestamp_ms: 1_000,
                    }],
                },
                None,
            )
            .expect("capture");
        let record = first_record(&db, "sess-3");
        assert!(!record.metadata.contains_key("code_path"));
        assert!(!db
            .graph_bfs(&[record.node_id], 1, TraversalDirection::Forward)
            .expect("bfs")
            .contains(&symbol_id));
    }

    /// FIND-1166: `write_cursor` never regresses a persisted capture cursor
    /// when called with an equal or lower timestamp (matching
    /// `mark_consolidated`). Single-writer lock serialization remains the
    /// strict precondition for concurrent callers.
    #[test]
    fn write_cursor_is_monotonic_and_never_regresses() {
        let (db, _dir) = open_embedded();
        let recorder = L0Recorder::new(db);
        let ns = cursor_namespace("sess-cursor-mono");

        recorder.write_cursor(&ns, 5_000).expect("advance to 5000");
        assert_eq!(recorder.read_cursor(&ns).expect("read"), Some(5_000));

        recorder.write_cursor(&ns, 3_000).expect("older ignored");
        assert_eq!(
            recorder.read_cursor(&ns).expect("read after older"),
            Some(5_000)
        );

        recorder.write_cursor(&ns, 5_000).expect("equal ignored");
        assert_eq!(
            recorder.read_cursor(&ns).expect("read after equal"),
            Some(5_000)
        );

        recorder.write_cursor(&ns, 7_500).expect("advance to 7500");
        assert_eq!(
            recorder.read_cursor(&ns).expect("read after advance"),
            Some(7_500)
        );
    }

    /// A `code_refs` list that does not line up with the messages is ignored,
    /// never a panic.
    #[test]
    fn misaligned_code_refs_are_ignored_without_panic() {
        let (db, _dir) = open_embedded();
        let result = L0Recorder::new(db.clone())
            .record_turn_with_options(
                &L0Capture {
                    session_id: "sess-4".into(),
                    messages: vec![L0Message {
                        id: None,
                        role: L0Role::User,
                        content: "no code ref here".into(),
                        timestamp_ms: 1_000,
                    }],
                },
                &L0CaptureOptions {
                    // Longer than the message list: the extra entry is ignored.
                    code_refs: vec![
                        Some(L0CodeRef {
                            path: "src/lib.rs".into(),
                            symbol: None,
                        }),
                        Some(L0CodeRef {
                            path: "src/other.rs".into(),
                            symbol: None,
                        }),
                    ],
                    ..L0CaptureOptions::default()
                },
            )
            .expect("capture");
        assert_eq!(result.recorded_count, 1);
    }
}
