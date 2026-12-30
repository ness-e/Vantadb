use serde::{Deserialize, Serialize};
use web_time::{SystemTime, UNIX_EPOCH};

use crate::node::RelFields;

/// Labeled directed edge with optional weight, reverse flag, properties and a
/// valid-time window.
///
/// Label stored as `label_id: u32` referencing a `LabelIntern` map.
/// Saves ~20-28 bytes per edge vs storing a `String` inline.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Edge {
    /// Target node ID.
    pub target: u128,
    /// Interned edge label (use LabelIntern to resolve).
    pub label_id: u32,
    /// Edge weight (defaults to 1.0).
    pub weight: f32,
    /// Whether this is a reverse edge.
    #[serde(default)]
    pub reverse: bool,
    /// Unix epoch milliseconds when this edge was created.
    /// Postcard records written before this field existed end the buffer
    /// here; the manual `Deserialize` below reads it as `0` for them.
    pub created_at_ms: u64,
    /// Arbitrary key/value metadata attached to the edge (empty by default).
    ///
    /// **Not part of `Edge`'s postcard body**: the body is frozen at its
    /// legacy 5-field shape so every persisted payload keeps decoding in
    /// every container. This field travels in the container trailer
    /// (`EdgeExt`, ADR-0046 §D1c) and defaults to empty when absent.
    #[serde(skip)]
    pub properties: RelFields,
    /// Start of the valid-time window (Unix ms), inclusive (ADR-0046 §D3).
    /// `0` means "unset" and is normalized to `created_at_ms` when the window
    /// is evaluated (ADR-0046 §D8 default). Travels in the container trailer
    /// like [`Edge::properties`].
    #[serde(skip)]
    pub valid_at_ms: u64,
    /// End of the valid-time window (Unix ms), exclusive; `None` = open-ended.
    /// Travels in the container trailer like [`Edge::properties`].
    #[serde(skip)]
    pub invalid_at_ms: Option<u64>,
}

impl Default for Edge {
    fn default() -> Self {
        Self {
            target: 0,
            label_id: 0,
            weight: 1.0,
            reverse: false,
            created_at_ms: 0,
            properties: RelFields::new(),
            valid_at_ms: 0,
            invalid_at_ms: None,
        }
    }
}

/// Manual `Deserialize` for [`Edge`].
///
/// postcard's `deserialize_struct` → `deserialize_tuple(fields.len())` fixes
/// the element count to the *current* struct shape (5 fields). When reading a
/// legacy record that predates `created_at_ms` (4 fields), postcard's
/// `SeqAccess::next_element_seed` returns `Err(DeserializeUnexpectedEnd)`
/// instead of `Ok(None)` once the buffer is exhausted, so `#[serde(default)]`
/// is never consulted. We therefore default the trailing field to `0`.
///
/// The SCH-09 fields (`properties`, validity window) are **deliberately not
/// read here**: they travel in the container trailer `EdgeExt` (ADR-0046
/// §D1c), because appending fields to this nested struct would over-read the
/// following container field on legacy payloads.
impl<'de> Deserialize<'de> for Edge {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        struct EdgeVisitor;

        impl<'de> serde::de::Visitor<'de> for EdgeVisitor {
            type Value = Edge;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("struct Edge")
            }

            fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
            where
                A: serde::de::SeqAccess<'de>,
            {
                let target = seq.next_element()?.unwrap_or_default();
                let label_id = seq.next_element()?.unwrap_or_default();
                let weight = seq.next_element()?.unwrap_or_default();
                let reverse = seq.next_element()?.unwrap_or_default();
                // Legacy records end here; postcard errors instead of `None`,
                // so swallow that and default to 0.
                let created_at_ms = seq.next_element::<u64>().ok().flatten().unwrap_or(0);
                Ok(Edge {
                    target,
                    label_id,
                    weight,
                    reverse,
                    created_at_ms,
                    ..Default::default()
                })
            }

            fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
            where
                A: serde::de::MapAccess<'de>,
            {
                let mut target = None;
                let mut label_id = None;
                let mut weight = None;
                let mut reverse = None;
                let mut created_at_ms = None;
                while let Some(key) = map.next_key::<String>()? {
                    match key.as_str() {
                        "target" => target = Some(map.next_value()?),
                        "label_id" => label_id = Some(map.next_value()?),
                        "weight" => weight = Some(map.next_value()?),
                        "reverse" => reverse = Some(map.next_value()?),
                        "created_at_ms" => created_at_ms = Some(map.next_value()?),
                        _ => {
                            let _: serde::de::IgnoredAny = map.next_value()?;
                        }
                    }
                }
                Ok(Edge {
                    target: target.unwrap_or_default(),
                    label_id: label_id.unwrap_or_default(),
                    weight: weight.unwrap_or_default(),
                    reverse: reverse.unwrap_or_default(),
                    created_at_ms: created_at_ms.unwrap_or(0),
                    ..Default::default()
                })
            }
        }

        deserializer.deserialize_struct(
            "Edge",
            &["target", "label_id", "weight", "reverse", "created_at_ms"],
            EdgeVisitor,
        )
    }
}

/// Weights for computing per-node eviction scores.
/// Used by `StorageEngine::evict_cold_nodes()` to decide which nodes
/// to evict when under memory pressure.
#[derive(Debug, Clone, Copy)]
pub struct EvictionWeights {
    /// Weight for hit count.
    pub hits: f64,
    /// Weight for confidence score.
    pub confidence: f64,
    /// Weight for importance score.
    pub importance: f64,
    /// Weight for recency score.
    pub recency: f64,
}

impl Edge {
    /// Create an edge with default weight (1.0) and `reverse: false`.
    pub fn new(target: u128, label_id: u32) -> Self {
        let created_at_ms = edge_created_at_now();
        Self {
            target,
            label_id,
            weight: 1.0,
            reverse: false,
            created_at_ms,
            properties: RelFields::new(),
            valid_at_ms: created_at_ms,
            invalid_at_ms: None,
        }
    }

    /// Create an edge with a custom weight.
    pub fn with_weight(target: u128, label_id: u32, weight: f32) -> Self {
        let created_at_ms = edge_created_at_now();
        Self {
            target,
            label_id,
            weight,
            reverse: false,
            created_at_ms,
            properties: RelFields::new(),
            valid_at_ms: created_at_ms,
            invalid_at_ms: None,
        }
    }

    /// Create a reverse edge (used for bidirectional traversal).
    pub fn reverse(target: u128, label_id: u32) -> Self {
        let created_at_ms = edge_created_at_now();
        Self {
            target,
            label_id,
            weight: 1.0,
            reverse: true,
            created_at_ms,
            properties: RelFields::new(),
            valid_at_ms: created_at_ms,
            invalid_at_ms: None,
        }
    }

    /// Create a forward edge with an explicit creation timestamp (Unix ms).
    pub fn with_timestamp(target: u128, label_id: u32, created_at_ms: u64) -> Self {
        Self {
            target,
            label_id,
            weight: 1.0,
            reverse: false,
            created_at_ms,
            properties: RelFields::new(),
            valid_at_ms: created_at_ms,
            invalid_at_ms: None,
        }
    }

    /// Effective start of the validity window: `valid_at_ms`, normalizing the
    /// "unset" sentinel `0` to `created_at_ms` (ADR-0046 §D8 default).
    fn effective_valid_at_ms(&self) -> u64 {
        if self.valid_at_ms == 0 {
            self.created_at_ms
        } else {
            self.valid_at_ms
        }
    }

    /// ADR-0046 §D3 predicate, same as `MemoryRecord::is_valid_at`: the edge
    /// is valid at `t_ms` iff `valid_at_ms <= t_ms < invalid_at_ms`;
    /// `invalid_at_ms = None` is open-ended.
    pub fn is_valid_at(&self, t_ms: u64) -> bool {
        self.effective_valid_at_ms() <= t_ms && self.invalid_at_ms.is_none_or(|inv| inv > t_ms)
    }

    /// True when the validity window `[valid_at_ms, invalid_at_ms)`
    /// intersects the inclusive query range `[from_ms, to_ms]` — the range
    /// convention of the `time_range` filter in [`crate::graph`]. An
    /// empty/inverted window (`valid_at_ms > invalid_at_ms`) is never in
    /// range, consistent with [`Edge::is_valid_at`].
    pub fn is_valid_in_range(&self, from_ms: u64, to_ms: u64) -> bool {
        let valid = self.effective_valid_at_ms();
        valid <= to_ms
            && self
                .invalid_at_ms
                .is_none_or(|inv| inv > from_ms.max(valid))
    }

    /// The other half of a bidirectional pair: same label, weight,
    /// properties, validity window and creation time as `self`, pointing at
    /// `target` with `reverse` flipped. Keeps both halves in sync by
    /// construction instead of by convention.
    pub fn mirror(&self, target: u128) -> Edge {
        Edge {
            target,
            reverse: !self.reverse,
            ..self.clone()
        }
    }
}

/// Current Unix epoch time in milliseconds, used as the default edge creation
/// timestamp. Falls back to `0` if the system clock predates the epoch.
fn edge_created_at_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

// ─── Container-level edge extension (SCH-09, ADR-0046 §D1c) ───────────────

/// Magic marking the start of an [`EdgeExt`] trailer: `b"SCH9"` as LE `u32`.
const EDGE_EXT_MAGIC: u32 = u32::from_le_bytes(*b"SCH9");

/// Version of the node-payload container that carries the edge extension.
///
/// ADR-0046 §D1c: the SCH-09 fields travel inside the v2 envelope
/// (`SCHEMA_VERSION = 2`), never a v3. Payloads written before this version
/// have no trailer and decode as version 1 (defaults).
pub(crate) const EDGE_EXT_VERSION: u8 = 2;

/// One edge's extension entry inside [`EdgeExt`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct EdgeExtEntry {
    /// Position of the edge in the node's `edges` vector.
    index: u32,
    /// Edge properties.
    properties: RelFields,
    /// Valid-time window start (Unix ms), inclusive.
    valid_at_ms: u64,
    /// Valid-time window end (Unix ms), exclusive; `None` = open-ended.
    invalid_at_ms: Option<u64>,
}

/// Versioned trailer carrying the SCH-09 edge metadata of a persisted node
/// payload (`NodeMetadata`, `UnifiedNode`).
///
/// `Edge`'s postcard body is frozen at its legacy 5-field shape, so every
/// payload written by older builds keeps decoding in every container
/// (`NodeMetadata`, whole-node KV, WAL). The extra edge data rides here,
/// appended at the END of the payload: older readers stop at the body and
/// ignore the trailing bytes (postcard), and newer readers see no trailer on
/// legacy payloads and fill defaults (version 1 → version 2).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct EdgeExt {
    entries: Vec<EdgeExtEntry>,
}

impl EdgeExt {
    /// Snapshot the non-default metadata of `edges`.
    ///
    /// An edge needs an entry only when it carries something the defaults
    /// (empty properties, `valid_at_ms == created_at_ms`, open-ended window)
    /// would lose.
    pub(crate) fn from_edges(edges: &[Edge]) -> Self {
        let entries = edges
            .iter()
            .enumerate()
            .filter(|(_, edge)| {
                !edge.properties.is_empty()
                    || edge.invalid_at_ms.is_some()
                    || edge.effective_valid_at_ms() != edge.created_at_ms
            })
            .map(|(index, edge)| EdgeExtEntry {
                index: index as u32,
                properties: edge.properties.clone(),
                valid_at_ms: edge.effective_valid_at_ms(),
                invalid_at_ms: edge.invalid_at_ms,
            })
            .collect();
        Self { entries }
    }

    /// Write the entries back into `edges` and materialize the ADR-0046 §D8
    /// default (`valid_at_ms := created_at_ms`) on every edge.
    pub(crate) fn apply(self, edges: &mut [Edge]) {
        for edge in edges.iter_mut() {
            edge.valid_at_ms = edge.created_at_ms;
            edge.invalid_at_ms = None;
            edge.properties = RelFields::new();
        }
        for entry in self.entries {
            if let Some(edge) = edges.get_mut(entry.index as usize) {
                edge.properties = entry.properties;
                edge.valid_at_ms = entry.valid_at_ms;
                edge.invalid_at_ms = entry.invalid_at_ms;
            }
        }
    }
}

impl Serialize for EdgeExt {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        let mut state = serializer.serialize_struct("EdgeExt", 3)?;
        state.serialize_field("magic", &EDGE_EXT_MAGIC)?;
        state.serialize_field("version", &EDGE_EXT_VERSION)?;
        state.serialize_field("entries", &self.entries)?;
        state.end()
    }
}

impl<'de> Deserialize<'de> for EdgeExt {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        struct EdgeExtVisitor;

        impl<'de> serde::de::Visitor<'de> for EdgeExtVisitor {
            type Value = EdgeExt;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("edge extension trailer")
            }

            /// postcard (the persisted format): the trailer is the LAST thing in
            /// the payload.
            /// - buffer exhausted before the magic ⇒ legacy payload (v1): defaults;
            /// - magic mismatch ⇒ foreign trailing data: ignored;
            /// - magic matches ⇒ this IS our trailer: a truncated version or
            ///   entries is corruption and errors loudly (AUDREP-45);
            /// - future version ⇒ entries are unknowable: defaults.
            fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
            where
                A: serde::de::SeqAccess<'de>,
            {
                let Some(magic) = seq.next_element::<u32>().ok().flatten() else {
                    return Ok(EdgeExt::default());
                };
                if magic != EDGE_EXT_MAGIC {
                    return Ok(EdgeExt::default());
                }
                let version = seq
                    .next_element::<u8>()?
                    .ok_or_else(|| serde::de::Error::invalid_length(1, &self))?;
                if version > EDGE_EXT_VERSION {
                    return Ok(EdgeExt::default());
                }
                let entries = seq
                    .next_element::<Vec<EdgeExtEntry>>()?
                    .ok_or_else(|| serde::de::Error::invalid_length(2, &self))?;
                Ok(EdgeExt { entries })
            }

            /// Self-describing formats (JSON in tests): same rules by key.
            fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
            where
                A: serde::de::MapAccess<'de>,
            {
                let mut magic = None;
                let mut version = None;
                let mut entries = None;
                while let Some(key) = map.next_key::<String>()? {
                    match key.as_str() {
                        "magic" => magic = Some(map.next_value::<u32>()?),
                        "version" => version = Some(map.next_value::<u8>()?),
                        "entries" => entries = Some(map.next_value::<Vec<EdgeExtEntry>>()?),
                        _ => {
                            let _: serde::de::IgnoredAny = map.next_value()?;
                        }
                    }
                }
                Ok(match (magic, version, entries) {
                    (Some(magic), Some(version), Some(entries))
                        if magic == EDGE_EXT_MAGIC && version <= EDGE_EXT_VERSION =>
                    {
                        EdgeExt { entries }
                    }
                    _ => EdgeExt::default(),
                })
            }
        }

        deserializer.deserialize_struct("EdgeExt", &["magic", "version", "entries"], EdgeExtVisitor)
    }
}

#[cfg(test)]
#[allow(missing_docs)]
mod tests {
    use super::*;
    use crate::node::FieldValue;

    #[test]
    fn test_edge_new() {
        let edge = Edge::new(42, 0);
        assert_eq!(edge.target, 42);
        assert_eq!(edge.label_id, 0);
        assert!((edge.weight - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn test_edge_with_weight() {
        let edge = Edge::with_weight(99, 1, 0.5);
        assert_eq!(edge.target, 99);
        assert_eq!(edge.label_id, 1);
        assert!((edge.weight - 0.5).abs() < f32::EPSILON);
    }

    // ── Temporal edge tests (COMP-021) ──

    /// Legacy 4-field shape persisted before `created_at_ms` existed.
    /// WAL/storage use postcard, so this byte-level round-trip proves
    /// `#[serde(default)]` keeps old datasets readable (`created_at_ms == 0`).
    #[derive(Serialize, Deserialize)]
    struct LegacyEdge {
        target: u128,
        label_id: u32,
        weight: f32,
        reverse: bool,
    }

    #[test]
    fn test_edge_backward_compat_postcard_default() {
        let legacy = LegacyEdge {
            target: 7,
            label_id: 3,
            weight: 0.5,
            reverse: false,
        };
        let bytes = postcard::to_allocvec(&legacy).unwrap();
        let edge: Edge = postcard::from_bytes(&bytes).unwrap();
        assert_eq!(edge.created_at_ms, 0, "missing field must default to 0");
        assert_eq!(edge.target, 7);
        assert_eq!(edge.label_id, 3);
        assert!((edge.weight - 0.5).abs() < f32::EPSILON);
        assert!(!edge.reverse);
        assert!(edge.properties.is_empty());
        assert_eq!(edge.valid_at_ms, 0);
        assert_eq!(edge.invalid_at_ms, None);
    }

    #[test]
    fn test_edge_with_timestamp() {
        let edge = Edge::with_timestamp(5, 2, 1_700_000_000_000);
        assert_eq!(edge.created_at_ms, 1_700_000_000_000);
        assert_eq!(edge.target, 5);
        assert!(!edge.reverse);
    }

    #[test]
    fn test_edge_default_timestamp_is_now() {
        let edge = Edge::new(1, 0);
        assert!(
            edge.created_at_ms > 0,
            "default created_at_ms must be wall-clock now, got {}",
            edge.created_at_ms
        );
    }

    // ── Edge properties + valid-time window (SCH-09, ADR-0046 §D1c) ──

    /// The on-disk shape right before SCH-09: five fields, no properties and no
    /// validity window. WAL/storage are postcard, so this byte-level shape is
    /// the compatibility contract: buffers written by 0.10.x must keep
    /// decoding after the new fields are appended.
    #[derive(Serialize)]
    struct LegacyEdge5 {
        target: u128,
        label_id: u32,
        weight: f32,
        reverse: bool,
        created_at_ms: u64,
    }

    /// NOTE (SCH-09): this test proves the edge-at-end-of-buffer case. The
    /// nested case (`NodeMetadata.edges` followed by `created_by_txn`,
    /// `UnifiedNode.edges` followed by `label_index`…) is covered by the
    /// versioned container trailer: `storage::engine::insert::tests::
    /// legacy_node_metadata_payload_decodes_with_edge_defaults` and
    /// `node::unified::tests::legacy_unified_node_payload_decodes_with_edge_defaults`.
    #[test]
    fn test_edge_backward_compat_postcard_5_field_shape() {
        let legacy = LegacyEdge5 {
            target: 9,
            label_id: 2,
            weight: 0.25,
            reverse: true,
            created_at_ms: 4242,
        };
        let bytes = postcard::to_allocvec(&legacy).unwrap();
        let edge: Edge = postcard::from_bytes(&bytes).unwrap();
        assert_eq!(edge.target, 9);
        assert_eq!(edge.label_id, 2);
        assert!(edge.reverse);
        assert_eq!(edge.created_at_ms, 4242);
        assert!(edge.properties.is_empty(), "legacy edge has no properties");
        assert_eq!(edge.valid_at_ms, 0, "the window is not in the edge body");
        assert_eq!(edge.invalid_at_ms, None, "absent invalid_at is open-ended");
        assert!(
            edge.is_valid_at(4242),
            "0 = unset normalizes to created_at_ms at evaluation"
        );
    }

    #[test]
    fn test_edge_postcard_roundtrip_preserves_properties_and_window() {
        // The body is frozen at 5 fields: properties/window never enter it,
        // they ride in the container trailer (`EdgeExt`). Legacy-shaped bytes
        // must be byte-identical.
        let mut edge = Edge::with_timestamp(3, 1, 100);
        edge.properties
            .insert("source".into(), FieldValue::String("zep".into()));
        edge.properties.insert("rank".into(), FieldValue::Int(2));
        edge.valid_at_ms = 150;
        edge.invalid_at_ms = Some(900);
        let bytes = postcard::to_allocvec(&edge).unwrap();
        let legacy = LegacyEdge5 {
            target: 3,
            label_id: 1,
            weight: 1.0,
            reverse: false,
            created_at_ms: 100,
        };
        assert_eq!(
            bytes,
            postcard::to_allocvec(&legacy).unwrap(),
            "edge body bytes must stay identical to the legacy 5-field shape"
        );
        let back: Edge = postcard::from_bytes(&bytes).unwrap();
        assert!(back.properties.is_empty(), "ext is not in the edge body");
        assert_eq!(back.valid_at_ms, 0);
        assert_eq!(back.invalid_at_ms, None);
    }

    #[test]
    fn test_edge_ext_roundtrip_preserves_non_default_metadata() {
        let mut edges = vec![
            Edge::with_timestamp(1, 0, 100),
            Edge::with_timestamp(2, 0, 200),
        ];
        edges[1]
            .properties
            .insert("k".into(), FieldValue::Bool(true));
        edges[1].valid_at_ms = 150;
        edges[1].invalid_at_ms = Some(300);

        let ext = EdgeExt::from_edges(&edges);
        assert_ne!(ext, EdgeExt::default());
        let bytes = postcard::to_allocvec(&ext).unwrap();
        let decoded: EdgeExt = postcard::from_bytes(&bytes).unwrap();
        let mut back = vec![
            Edge::with_timestamp(1, 0, 100),
            Edge::with_timestamp(2, 0, 200),
        ];
        decoded.apply(&mut back);
        assert_eq!(back, edges, "trailer roundtrip is exact");
    }

    #[test]
    fn test_edge_ext_absent_or_foreign_trailer_is_default() {
        let empty: EdgeExt = postcard::from_bytes(&[]).unwrap();
        assert_eq!(empty, EdgeExt::default(), "legacy payload has no trailer");

        #[derive(Serialize)]
        struct Probe {
            magic: u32,
            version: u8,
            entries: Vec<u8>,
        }
        let foreign = postcard::to_allocvec(&Probe {
            magic: 0xDEAD_BEEF,
            version: 2,
            entries: vec![],
        })
        .unwrap();
        let ext: EdgeExt = postcard::from_bytes(&foreign).unwrap();
        assert_eq!(ext, EdgeExt::default(), "foreign trailer is ignored");

        let future = postcard::to_allocvec(&Probe {
            magic: EDGE_EXT_MAGIC,
            version: EDGE_EXT_VERSION + 1,
            entries: vec![],
        })
        .unwrap();
        let ext: EdgeExt = postcard::from_bytes(&future).unwrap();
        assert_eq!(ext, EdgeExt::default(), "future version is ignored");
    }

    #[test]
    fn test_edge_ext_apply_normalizes_default_window() {
        let mut edges = vec![Edge::with_timestamp(1, 0, 500)];
        EdgeExt::default().apply(&mut edges);
        assert_eq!(edges[0].valid_at_ms, 500, "valid_at := created_at");
        assert_eq!(edges[0].invalid_at_ms, None);
    }

    #[test]
    fn test_edge_is_valid_at_half_open_window() {
        let mut edge = Edge::with_timestamp(1, 0, 100);
        edge.valid_at_ms = 100;
        edge.invalid_at_ms = Some(200);
        assert!(!edge.is_valid_at(99), "before the start bound");
        assert!(edge.is_valid_at(100), "start is inclusive");
        assert!(edge.is_valid_at(199));
        assert!(!edge.is_valid_at(200), "end is exclusive");
        edge.invalid_at_ms = None;
        assert!(edge.is_valid_at(u64::MAX), "open-ended never expires");
    }

    #[test]
    fn test_edge_unset_valid_at_normalizes_to_created_at() {
        let edge = Edge::with_timestamp(1, 0, 500);
        assert_eq!(edge.valid_at_ms, 500, "constructors default to created_at");
        let legacy = Edge {
            valid_at_ms: 0,
            ..edge
        };
        assert!(!legacy.is_valid_at(499));
        assert!(
            legacy.is_valid_at(500),
            "0 = unset normalizes to created_at_ms"
        );
    }

    #[test]
    fn test_edge_is_valid_in_range_inclusive() {
        let mut edge = Edge::with_timestamp(1, 0, 100);
        edge.valid_at_ms = 100;
        edge.invalid_at_ms = Some(200);
        assert!(
            edge.is_valid_in_range(50, 100),
            "window starts at the range end"
        );
        assert!(edge.is_valid_in_range(150, 150), "single instant inside");
        assert!(edge.is_valid_in_range(199, 400));
        assert!(
            !edge.is_valid_in_range(200, 400),
            "window ended at the range start"
        );
        assert!(
            !edge.is_valid_in_range(0, 99),
            "window starts after the range end"
        );
        // Inverted window: no instant is valid, so no range intersects it.
        edge.invalid_at_ms = Some(50);
        assert!(!edge.is_valid_in_range(0, 1000));
        assert!(!edge.is_valid_at(60));
    }

    #[test]
    fn test_edge_mirror_copies_metadata_and_flips_reverse() {
        let mut edge = Edge::with_weight(7, 3, 0.5);
        edge.properties.insert("k".into(), FieldValue::Int(1));
        edge.valid_at_ms = 10;
        edge.invalid_at_ms = Some(20);
        let mirrored = edge.mirror(99);
        assert_eq!(mirrored.target, 99, "mirror points at the other endpoint");
        assert!(mirrored.reverse, "mirror flips the direction flag");
        assert_eq!(mirrored.label_id, edge.label_id);
        assert!((mirrored.weight - 0.5).abs() < f32::EPSILON);
        assert_eq!(mirrored.created_at_ms, edge.created_at_ms);
        assert_eq!(mirrored.properties, edge.properties);
        assert_eq!(mirrored.valid_at_ms, edge.valid_at_ms);
        assert_eq!(mirrored.invalid_at_ms, edge.invalid_at_ms);
    }
}
