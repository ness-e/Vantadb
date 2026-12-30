//! Semantic event log for memory-state transitions (MEMG-26).
//!
//! Boundary spec and decisions: `docs/dev/research/memg-26-event-log.md`.
//!
//! This is **not** a WAL replacement (durability stays in the WAL), **not** the
//! audit trail (`src/audit.rs`), **not** generation provenance
//! (`memory_generation_log`, MEM-41), **not** record lineage (which is the
//! current state on the record) and **not** the sync transport (FIND-303).
//! It answers causal history: what happened to a memory, declared by whom,
//! citing which refs, under a stable content-addressed `event_id`.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use sha2::{Digest, Sha256};
use thiserror::Error;

use vantadb::sdk::{Embedded, MemoryInput, MemoryListOptions, MemoryMetadata};

use crate::core::conversation::{now_ms, sanitize_component, sanitize_key};

/// Keep-recent cap per session: the newest `MAX_EVENTS_PER_SESSION` events
/// survive; older ones are deleted on write once the cap is exceeded.
pub const MAX_EVENTS_PER_SESSION: usize = 100;

/// Errors surfaced by the semantic event log. Best-effort writes never
/// propagate these (see [`record_best_effort`]).
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum EventLogError {
    /// Storage failure.
    #[error("vantadb: {0}")]
    Vanta(#[from] vantadb::error::Error),
    /// Malformed payload (unknown `event_type`/`actor` tokens included).
    #[error("malformed semantic event payload: {0}")]
    Serde(#[from] serde_json::Error),
    /// Semantically invalid envelope (empty session, confidence out of range).
    #[error("invalid semantic event: {0}")]
    Invalid(String),
}

/// Memory-state transition recorded by the semantic log.
///
/// Wire literals are `PascalCase`; an unknown token is a parse error, never
/// inferred. Host-level events (`Task*`, `Decision*`, `ArtifactChanged`,
/// `SourceObserved`) are deliberately not memory events (boundary doc §2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum MemoryEventType {
    /// An L1 record was persisted (store/update/merge).
    #[serde(rename = "MemoryCaptured")]
    Captured,
    /// A record was derived from parent records.
    #[serde(rename = "MemoryDerived")]
    Derived,
    /// A record superseded another.
    #[serde(rename = "MemorySuperseded")]
    Superseded,
    /// Confidence/validity was affirmed.
    #[serde(rename = "MemoryValidated")]
    Validated,
    /// Content was quarantined.
    #[serde(rename = "MemoryQuarantined")]
    Quarantined,
    /// A dream promotion was applied.
    #[serde(rename = "MemoryPromoted")]
    Promoted,
}

/// Who/what produced an event. Wire grammar: `system` | `agent:<id>` |
/// `user:<id>`.
///
/// This is a **declaration by the host**, not authentication: an embedded
/// database has no user identity, so the pipeline defaults to
/// [`EventActor::System`] and never infers the actor from content.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum EventActor {
    /// The pipeline itself (default for an embedded database).
    #[default]
    System,
    /// A named agent.
    Agent(String),
    /// A named end user.
    User(String),
}

impl EventActor {
    /// Parse the wire form; `None` for an unknown kind or an empty id.
    pub fn parse(raw: &str) -> Option<Self> {
        if raw == "system" {
            return Some(Self::System);
        }
        let (kind, id) = raw.split_once(':')?;
        if id.is_empty() {
            return None;
        }
        match kind {
            "agent" => Some(Self::Agent(id.to_string())),
            "user" => Some(Self::User(id.to_string())),
            _ => None,
        }
    }

    /// Wire form (`system` | `agent:<id>` | `user:<id>`).
    pub fn as_wire(&self) -> String {
        match self {
            Self::System => "system".to_string(),
            Self::Agent(id) => format!("agent:{id}"),
            Self::User(id) => format!("user:{id}"),
        }
    }
}

impl Serialize for EventActor {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.as_wire())
    }
}

impl<'de> Deserialize<'de> for EventActor {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Self::parse(&raw)
            .ok_or_else(|| serde::de::Error::custom(format!("unknown actor wire form: {raw:?}")))
    }
}

/// Outcome of the transition an event records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum EventResult {
    /// The transition happened.
    #[default]
    Ok,
    /// It was attempted and failed (the error goes in `evidence`).
    Failed,
    /// It replaced a previous state.
    Superseded,
}

fn default_evidence() -> serde_json::Value {
    serde_json::Value::Object(serde_json::Map::new())
}

/// One semantic event of the memory log: the envelope of the spec
/// (`docs/api/memory-events.md` §Envelope), minus nothing.
///
/// `event_id` is **not** stored: it is derived from the identity fields
/// ([`MemoryEvent::event_id`]), so it can never go stale and any reader can
/// recompute it. The storage key is an ordered address, not the identity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemoryEvent {
    /// What kind of transition this is.
    pub event_type: MemoryEventType,
    /// Wall-clock epoch ms of the occurrence, not of logging.
    pub timestamp_ms: u64,
    /// Declared actor (never inferred).
    #[serde(default)]
    pub actor: EventActor,
    /// Optional scope coordinate ("" = unscoped).
    #[serde(default)]
    pub project: String,
    /// Session key the event belongs to.
    pub session: String,
    /// Optional scope coordinate ("" = unscoped).
    #[serde(default)]
    pub task: String,
    /// Namespace (or URI) the event was observed in.
    #[serde(default)]
    pub source: String,
    /// `ns:key` records consumed.
    #[serde(default)]
    pub input_refs: Vec<String>,
    /// `ns:key` records produced.
    #[serde(default)]
    pub output_refs: Vec<String>,
    /// Decision ids this event supports or implements (opaque).
    #[serde(default)]
    pub decision_refs: Vec<String>,
    /// Advisory causal parent event id; a missing parent never invalidates
    /// the child.
    #[serde(default)]
    pub causal_parent: Option<String>,
    /// Declared confidence in `[0, 1]` (`1.0` = mechanical fact).
    #[serde(default = "default_confidence")]
    pub confidence: f32,
    /// Outcome of the transition.
    #[serde(default)]
    pub result: EventResult,
    /// Type-specific, non-sensitive payload (ids, hashes, counts, run ids);
    /// never memory content, prompts or key material.
    #[serde(default = "default_evidence")]
    pub evidence: serde_json::Value,
}

fn default_confidence() -> f32 {
    1.0
}

/// Canonical JSON text of `value` with object keys sorted at every depth
/// (arrays keep their order). Makes [`MemoryEvent::event_id`] independent of
/// `serde_json`'s map ordering.
fn canonical_json(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::Object(map) => {
            let mut entries: Vec<(&String, &serde_json::Value)> = map.iter().collect();
            entries.sort_by(|a, b| a.0.cmp(b.0));
            let fields: Vec<String> = entries
                .into_iter()
                .map(|(key, val)| {
                    format!(
                        "{}:{}",
                        serde_json::to_string(key).unwrap_or_default(),
                        canonical_json(val)
                    )
                })
                .collect();
            format!("{{{}}}", fields.join(","))
        }
        serde_json::Value::Array(items) => {
            let elems: Vec<String> = items.iter().map(canonical_json).collect();
            format!("[{}]", elems.join(","))
        }
        other => other.to_string(),
    }
}

impl MemoryEvent {
    /// New event for `event_type` in `session_key`, stamped with the current
    /// wall clock and a `system` actor; everything else takes the spec default.
    pub fn new(event_type: MemoryEventType, session_key: &str) -> Self {
        Self {
            event_type,
            timestamp_ms: now_ms(),
            actor: EventActor::System,
            project: String::new(),
            session: session_key.to_string(),
            task: String::new(),
            source: String::new(),
            input_refs: Vec::new(),
            output_refs: Vec::new(),
            decision_refs: Vec::new(),
            causal_parent: None,
            confidence: 1.0,
            result: EventResult::Ok,
            evidence: default_evidence(),
        }
    }

    /// `MemoryCaptured` for a persisted L1 record: cites `source_ns:record_id`
    /// as the produced ref.
    pub fn captured(session_key: &str, source_ns: &str, record_id: &str) -> Self {
        let mut event = Self::new(MemoryEventType::Captured, session_key);
        event.source = source_ns.to_string();
        event.output_refs.push(format!("{source_ns}:{record_id}"));
        event
    }

    /// Stable, content-addressed id: `evt-` + 128 bits of SHA-256 over every
    /// identity field (length-prefixed, serde-deterministic encoding;
    /// `confidence` by `to_bits`). Same fact → same id in any process or
    /// namespace, no coordinator; a changed field → a different id
    /// (corrections are new events).
    pub fn event_id(&self) -> String {
        fn feed<T: Serialize>(hasher: &mut Sha256, value: &T) {
            // Every fed shape is infallibly serializable (enums, strings,
            // vectors of strings, u64); the fallback is unreachable, not a
            // silent encoding of an error.
            let bytes = serde_json::to_vec(value).unwrap_or_default();
            hasher.update((bytes.len() as u64).to_le_bytes());
            hasher.update(&bytes);
        }
        let mut hasher = Sha256::new();
        feed(&mut hasher, &self.event_type);
        feed(&mut hasher, &self.timestamp_ms);
        feed(&mut hasher, &self.actor);
        for field in [&self.project, &self.session, &self.task, &self.source] {
            feed(&mut hasher, field);
        }
        feed(&mut hasher, &self.input_refs);
        feed(&mut hasher, &self.output_refs);
        feed(&mut hasher, &self.decision_refs);
        feed(&mut hasher, &self.causal_parent);
        hasher.update(self.confidence.to_bits().to_le_bytes());
        feed(&mut hasher, &self.result);
        // Canonicalized: the id must not depend on serde_json's map ordering
        // (a `preserve_order` feature flip would otherwise silently change it).
        feed(&mut hasher, &canonical_json(&self.evidence));
        let digest = hasher.finalize();
        let hex: String = digest[..16].iter().map(|b| format!("{b:02x}")).collect();
        format!("evt-{hex}")
    }

    /// Validate the envelope invariants (non-empty session, finite confidence
    /// in `[0, 1]`).
    fn validate(&self) -> Result<(), EventLogError> {
        if self.session.trim().is_empty() {
            return Err(EventLogError::Invalid(
                "session must not be empty".to_string(),
            ));
        }
        if !self.confidence.is_finite() || !(0.0..=1.0).contains(&self.confidence) {
            return Err(EventLogError::Invalid(format!(
                "confidence must be finite in [0, 1], got {}",
                self.confidence
            )));
        }
        Ok(())
    }

    /// One NDJSON line: the envelope plus the derived `event_id`.
    pub fn to_line(&self) -> Result<String, EventLogError> {
        self.validate()?;
        let mut value = serde_json::to_value(self)?;
        if let serde_json::Value::Object(map) = &mut value {
            map.insert(
                "event_id".to_string(),
                serde_json::Value::String(self.event_id()),
            );
        }
        Ok(serde_json::to_string(&value)?)
    }

    /// Parse one NDJSON line; unknown `event_type`/`actor` tokens and invalid
    /// envelopes are rejected (never inferred).
    pub fn from_line(line: &str) -> Result<Self, EventLogError> {
        let event: Self = serde_json::from_str(line)?;
        event.validate()?;
        Ok(event)
    }
}

/// `memevt/<sanitized-session>`: namespace of the semantic event log.
pub fn event_namespace(session_key: &str) -> String {
    format!("memevt/{}", sanitize_component(session_key, 128, false))
}

/// Append one event and return its storage key. Errors propagate (testable
/// path); production callers use [`record_best_effort`].
pub fn try_record(db: &Embedded, event: &MemoryEvent) -> Result<String, EventLogError> {
    if event.session.trim().is_empty() {
        return Err(EventLogError::Invalid(
            "session must not be empty".to_string(),
        ));
    }
    let ns = event_namespace(&event.session);
    let key = format!("{:013}_{}", event.timestamp_ms, event.event_id());
    db.put(MemoryInput {
        namespace: ns.clone(),
        key: key.clone(),
        payload: event.to_line()?,
        metadata: MemoryMetadata::new(),
        ..Default::default()
    })?;
    enforce_cap(db, &ns)?;
    Ok(key)
}

/// Best-effort append: a log failure is logged and swallowed, so it can never
/// fail the memory operation that produced the event (Principio 4).
pub fn record_best_effort(db: &Embedded, event: &MemoryEvent) {
    if let Err(err) = try_record(db, event) {
        tracing::warn!(
            event_type = ?event.event_type,
            error = %err,
            "[evlog] write failed best-effort; memory operation remains successful"
        );
    }
}

/// Keep only the newest [`MAX_EVENTS_PER_SESSION`] entries in `ns`.
fn enforce_cap(db: &Embedded, ns: &str) -> Result<(), EventLogError> {
    // ponytail: one bounded page (cap 100 < 1000); if the cap ever exceeds the
    // page, excess converges over successive writes. Eviction is by timestamp,
    // not write age: a clock that goes backwards can evict the just-written
    // event. Upgrade: amortized per-session counter + insertion order.
    let page = db.list(
        ns,
        MemoryListOptions {
            limit: 1000,
            ..Default::default()
        },
    )?;
    let mut keys: Vec<String> = page.records.into_iter().map(|r| r.key).collect();
    if keys.len() <= MAX_EVENTS_PER_SESSION {
        return Ok(());
    }
    // Zero-padded keys sort lexicographically = chronologically; oldest first.
    keys.sort();
    let excess = keys.len() - MAX_EVENTS_PER_SESSION;
    for key in &keys[..excess] {
        db.delete(ns, key)?;
    }
    Ok(())
}

/// Consult a session's event log, optionally filtered by event type, ordered
/// oldest → newest by `timestamp_ms`.
pub fn query_session(
    db: &Embedded,
    session_key: &str,
    event_type: Option<MemoryEventType>,
) -> Result<Vec<MemoryEvent>, EventLogError> {
    let ns = event_namespace(session_key);
    let mut events = Vec::new();
    let mut cursor: Option<usize> = None;
    loop {
        let page = db.list(
            &ns,
            MemoryListOptions {
                limit: 1000,
                cursor,
                ..Default::default()
            },
        )?;
        for record in page.records {
            match MemoryEvent::from_line(&record.payload) {
                Ok(event) => {
                    if event_type.is_none_or(|wanted| event.event_type == wanted) {
                        events.push(event);
                    }
                }
                Err(err) => {
                    tracing::debug!(key = %record.key, error = %err, "event log entry failed to deserialize; skipped");
                }
            }
        }
        match page.next_cursor {
            Some(next) => cursor = Some(next),
            None => break,
        }
    }
    events.sort_by_key(|e| e.timestamp_ms);
    Ok(events)
}

/// Storage keys of the events in `session_key`'s log that cite any id in
/// `erased_ids` (through `input_refs`/`output_refs`/`decision_refs`, matched on
/// the `key` part of `ns:key`; a ref without `:` matches whole).
///
/// Both the logical id and its storage form (`sanitize_key`) are matched, so a
/// caller that passes either purges the event. Unreadable payloads fail
/// closed: they are matched against the raw payload text (an erasure must not
/// leave a citing event behind because its schema evolved) and logged.
/// `decision_refs` are opaque and compared against the same ids: over-purging
/// is the safe direction for erasure.
///
/// Read-only: the erasure caller decides the mode (plain delete vs certified
/// byte rewrite) so a `Certified` forget can attest them in its single
/// rewrite.
pub fn event_keys_for_ids(
    db: &Embedded,
    session_key: &str,
    erased_ids: &[String],
) -> Result<Vec<String>, EventLogError> {
    if erased_ids.is_empty() {
        return Ok(Vec::new());
    }
    // Compare canonical storage forms on both sides: a caller may pass the raw
    // record id or the already-sanitized key (storage uses `sanitize_key`), and
    // the two must match. Distinct ids that collide after sanitization are the
    // same storage identity anyway; over-purging is the safe direction.
    let mut targets: Vec<String> = erased_ids.iter().map(|id| sanitize_key(id)).collect();
    targets.sort();
    targets.dedup();
    let ns = event_namespace(session_key);
    let mut keys = Vec::new();
    let mut cursor: Option<usize> = None;
    loop {
        let page = db.list(
            &ns,
            MemoryListOptions {
                limit: 1000,
                cursor,
                ..Default::default()
            },
        )?;
        for record in page.records {
            let cites = match MemoryEvent::from_line(&record.payload) {
                Ok(event) => refs_cite(&event, &targets),
                Err(err) => {
                    tracing::warn!(
                        key = %record.key,
                        error = %err,
                        "unreadable event payload during erasure; matching raw payload"
                    );
                    erased_ids
                        .iter()
                        .chain(targets.iter())
                        .any(|id| record.payload.contains(id))
                }
            };
            if cites {
                keys.push(record.key);
            }
        }
        match page.next_cursor {
            Some(next) => cursor = Some(next),
            None => break,
        }
    }
    Ok(keys)
}

/// Does the event cite any of `targets` (canonical storage forms) through its
/// refs?
fn refs_cite(event: &MemoryEvent, targets: &[String]) -> bool {
    event
        .input_refs
        .iter()
        .chain(&event.output_refs)
        .chain(&event.decision_refs)
        .any(|reference| {
            let key = reference
                .split_once(':')
                .map_or(reference.as_str(), |(_, k)| k);
            let canonical = sanitize_key(key);
            targets.iter().any(|id| id == &canonical)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use vantadb::config::Config;
    use vantadb::sdk::Embedded;
    use vantadb::storage::BackendKind;

    fn test_db() -> Embedded {
        Embedded::open_with_config(Config {
            backend_kind: BackendKind::InMemory,
            read_only: false,
            ..Config::default()
        })
        .expect("open in-memory db")
    }

    fn event(ty: MemoryEventType, ts: u64) -> MemoryEvent {
        let mut e = MemoryEvent::new(ty, "sess-a");
        e.timestamp_ms = ts;
        e
    }

    #[test]
    fn event_id_is_content_addressed_and_stable() {
        let mut a = MemoryEvent::captured("sess-a", "l1/sess-a", "rec-1");
        let mut b = MemoryEvent::captured("sess-a", "l1/sess-a", "rec-1");
        a.timestamp_ms = 7;
        b.timestamp_ms = 7;
        assert_eq!(a.event_id(), b.event_id());
        assert!(a.event_id().starts_with("evt-"));
        assert_eq!(a.event_id().len(), 4 + 32);

        let mut c = a.clone();
        c.output_refs.push("l1/sess-a:rec-2".into());
        assert_ne!(a.event_id(), c.event_id(), "identity changes with content");

        // Evidence participates in identity, but its key order does not:
        // canonicalization makes the id independent of serde_json map ordering.
        let mut d = a.clone();
        d.evidence = serde_json::json!({"b": 1, "a": {"y": 2, "x": 1}});
        let mut e = a.clone();
        e.evidence = serde_json::json!({"a": {"x": 1, "y": 2}, "b": 1});
        assert_eq!(
            d.event_id(),
            e.event_id(),
            "evidence key order is canonical"
        );
        assert_ne!(
            d.event_id(),
            a.event_id(),
            "evidence participates in identity"
        );
    }

    #[test]
    fn wire_round_trip_preserves_fields_and_id() {
        let mut e = MemoryEvent::captured("sess-a", "l1/sess-a", "rec-1");
        e.timestamp_ms = 42;
        e.actor = EventActor::Agent("sub-ego-3".into());
        e.causal_parent = Some("evt-parent".into());
        e.evidence = serde_json::json!({"run_id": "dream-1"});
        let line = e.to_line().expect("serialize");
        let back = MemoryEvent::from_line(&line).expect("parse");
        assert_eq!(back, e);
        assert_eq!(back.event_id(), e.event_id());
    }

    #[test]
    fn unknown_event_type_is_rejected() {
        let line = r#"{"event_type":"MemoryTeleported","session":"s","timestamp_ms":1}"#;
        assert!(MemoryEvent::from_line(line).is_err());
    }

    #[test]
    fn actor_wire_forms_parse_and_unknown_kinds_are_rejected() {
        assert_eq!(EventActor::parse("system"), Some(EventActor::System));
        assert_eq!(
            EventActor::parse("agent:7"),
            Some(EventActor::Agent("7".into()))
        );
        assert_eq!(
            EventActor::parse("user:ana"),
            Some(EventActor::User("ana".into()))
        );
        assert_eq!(EventActor::parse("robot:7"), None);
        assert_eq!(EventActor::parse("agent:"), None);
        assert_eq!(EventActor::parse(""), None);
        assert_eq!(EventActor::Agent("7".into()).as_wire(), "agent:7");

        let line =
            r#"{"event_type":"MemoryCaptured","session":"s","timestamp_ms":1,"actor":"robot:7"}"#;
        assert!(MemoryEvent::from_line(line).is_err());
    }

    #[test]
    fn invalid_confidence_or_session_are_rejected() {
        let mut e = event(MemoryEventType::Captured, 1);
        e.confidence = 1.5;
        assert!(e.to_line().is_err());
        e.confidence = f32::NAN;
        assert!(e.to_line().is_err());
        e.confidence = 1.0;
        e.session = "  ".into();
        assert!(try_record(&test_db(), &e).is_err());
    }

    #[test]
    fn namespace_sanitizes_session() {
        assert_eq!(event_namespace("session a/b"), "memevt/session_a_b");
        assert_eq!(event_namespace("plain"), "memevt/plain");
    }

    #[test]
    fn query_orders_by_timestamp_and_filters_by_type() {
        let db = test_db();
        for (ty, ts) in [
            (MemoryEventType::Captured, 300),
            (MemoryEventType::Superseded, 100),
            (MemoryEventType::Captured, 200),
        ] {
            try_record(&db, &event(ty, ts)).expect("record");
        }
        let all = query_session(&db, "sess-a", None).expect("query");
        assert_eq!(
            all.iter().map(|e| e.timestamp_ms).collect::<Vec<_>>(),
            vec![100, 200, 300]
        );
        let captured =
            query_session(&db, "sess-a", Some(MemoryEventType::Captured)).expect("query");
        assert_eq!(
            captured.iter().map(|e| e.timestamp_ms).collect::<Vec<_>>(),
            vec![200, 300]
        );
        assert!(query_session(&db, "other", None).expect("query").is_empty());
    }

    #[test]
    fn cap_keeps_most_recent_events() {
        let db = test_db();
        for ts in 0..MAX_EVENTS_PER_SESSION as u64 + 3 {
            try_record(&db, &event(MemoryEventType::Captured, ts)).expect("record");
        }
        let all = query_session(&db, "sess-a", None).expect("query");
        assert_eq!(all.len(), MAX_EVENTS_PER_SESSION);
        assert_eq!(all.first().expect("non-empty").timestamp_ms, 3);
    }

    #[test]
    fn erasure_matches_sanitized_ids_and_fails_closed_on_unreadable_payloads() {
        let db = test_db();
        let mut event = MemoryEvent::captured("sess-a", "l1/sess-a", "rec a/b");
        event.timestamp_ms = 1;
        try_record(&db, &event).expect("record");

        // The ref holds the raw id; a caller may pass the storage form.
        let keys = event_keys_for_ids(&db, "sess-a", &["rec_a_b".to_string()]).expect("match");
        assert_eq!(keys.len(), 1);

        // A payload that cannot be parsed but mentions an erased id is matched
        // conservatively (fail closed), never skipped silently.
        db.put(MemoryInput {
            namespace: event_namespace("sess-a"),
            key: "0000000000002_broken".into(),
            payload: r#"{"output_refs":["l1/sess-a:rec-9"]"#.into(),
            ..Default::default()
        })
        .expect("seed broken payload");
        let keys = event_keys_for_ids(&db, "sess-a", &["rec-9".to_string()]).expect("match broken");
        assert_eq!(keys, vec!["0000000000002_broken".to_string()]);
    }

    #[test]
    fn event_keys_for_ids_matches_refs_only() {
        let db = test_db();
        let mut first = MemoryEvent::captured("sess-a", "l1/sess-a", "rec-1");
        first.timestamp_ms = 1;
        let mut second = MemoryEvent::captured("sess-a", "l1/sess-a", "rec-2");
        second.timestamp_ms = 2;
        try_record(&db, &first).expect("record 1");
        try_record(&db, &second).expect("record 2");

        let keys = event_keys_for_ids(&db, "sess-a", &["rec-1".to_string()]).expect("match");
        assert_eq!(keys.len(), 1);
        assert!(event_keys_for_ids(&db, "sess-a", &[])
            .expect("empty")
            .is_empty());
        assert!(event_keys_for_ids(&db, "sess-a", &["rec-9".to_string()])
            .expect("miss")
            .is_empty());
    }
}
