//! Persistent textual index primitives for memory payloads.
//!
//! The text index is a derived materialization. Canonical memory records remain
//! the source of truth; this module owns only tokenization, key shape, compact
//! posting/stat values, and write-op construction.

use crate::backend::{BackendPartition, BackendWriteOp};
use crate::error::{Error, Result};
#[cfg(feature = "advanced-tokenizer")]
use crate::tokenizer::{tokenize_advanced, AdvancedTokenizerConfig};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

/// Schema version with advanced tokenizer support.
///
/// v6 (`FIND-283`): the payload is projected to its declared content before
/// tokenizing (`indexable_text`), so the indexed text of a record changed.
/// Every index written by an older build is stale: BM25 refuses to read it
/// (`ensure_text_index_query_ready`) until a writable open rebuilds it
/// (`ensure_text_index_current_with`) or `rebuild_index` runs.
#[cfg(feature = "advanced-tokenizer")]
pub(crate) const TEXT_INDEX_SCHEMA_VERSION: u32 = 6;
/// Schema version with basic tokenizer support (v5, `FIND-283` — see the
/// advanced variant for the rebuild contract).
#[cfg(not(feature = "advanced-tokenizer"))]
pub(crate) const TEXT_INDEX_SCHEMA_VERSION: u32 = 5;
/// Name of the built-in tokenizer.
pub(crate) const TOKENIZER_NAME: &str = "lowercase-alnum";
/// Version of the built-in tokenizer (v2: Unicode alphanumeric, EGO-04).
pub(crate) const TOKENIZER_VERSION: u32 = 2;
/// Name of the advanced (tantivy-multilingual) tokenizer.
#[cfg(feature = "advanced-tokenizer")]
pub(crate) const ADVANCED_TOKENIZER_NAME: &str = "tantivy-multilingual";
/// Version of the advanced tokenizer.
#[cfg(feature = "advanced-tokenizer")]
pub(crate) const ADVANCED_TOKENIZER_VERSION: u32 = 1;
/// Storage key format description (the two tags are fixed-width, so there is
/// no separator between them — `FIND-513`).
pub(crate) const KEY_FORMAT: &str = "namespace\\0tag8(token)tag8(record_key)";
/// Key format of the **keyed** layout (`FIND-829`): the tags are HMACs.
pub(crate) const KEY_FORMAT_KEYED: &str = "namespace\\0tag8k(token)tag8k(record_key)";
/// BM25 k1 parameter.
pub(crate) const BM25_K1: f32 = 1.2;
/// BM25 b parameter.
pub(crate) const BM25_B: f32 = 0.75;

/// Length of a blind tag in bytes.
pub(crate) const BLIND_TAG_LEN: usize = 8;

const INTERNAL_PREFIX: &[u8] = b"\xffvanta_text_v4\0";
/// Marker of the keyed text-index layout (`FIND-829`): the internal keys of a
/// database whose index tags are HMACs.
const INTERNAL_PREFIX_KEYED: &[u8] = b"\xffvanta_text_v5\0";
const TERM_STATS_TAG: &[u8] = b"term\0";
const DOC_STATS_TAG: &[u8] = b"doc\0";
const NAMESPACE_STATS_TAG: &[u8] = b"ns\0";

/// Domain separator of the token tag (`FIND-513`).
const TOKEN_TAG_DOMAIN: &[u8] = b"vanta:text-index:token:v4\0";
/// Domain separator of the record tag (`FIND-513`).
const RECORD_TAG_DOMAIN: &[u8] = b"vanta:text-index:record:v4\0";
/// Domain separator of the namespace-index record tag (`FIND-830`).
pub(crate) const NAMESPACE_INDEX_RECORD_DOMAIN: &[u8] = b"vanta:derived-index:namespace:v2\0";
/// Domain separator of the payload-index record tag (`FIND-830`).
pub(crate) const PAYLOAD_INDEX_RECORD_DOMAIN: &[u8] = b"vanta:derived-index:payload:v2\0";
/// Domain separator of the sparse posting record tag (`FIND-830`).
pub(crate) const SPARSE_RECORD_DOMAIN: &[u8] = b"vanta:sparse-index:record:v2\0";

/// HKDF `info` root of the blind keys (`FIND-829`, `ADR-0057` D2).
#[cfg(feature = "encryption")]
const BLIND_INFO_ROOT: &[u8] = b"vanta:index-blind:v1";

/// One of the five tag families (`FIND-829`).
///
/// Each family gets its **own** HKDF subkey, preserving the domain separation
/// `FIND-830` introduced: a tag from one keyspace cannot be replayed into
/// another even if the `HMAC` message were identical.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TagFamily {
    /// Token tag of the text index.
    Token,
    /// Record tag of the text index (postings and doc stats).
    Record,
    /// Record tag of the derived namespace index.
    DerivedNamespace,
    /// Record tag of the derived payload index.
    DerivedPayload,
    /// Record tag of the sparse posting index.
    SparseRecord,
}

impl TagFamily {
    /// The `info` suffix that names this family in `HKDF-SHA256`.
    #[cfg(feature = "encryption")]
    const fn info(self) -> &'static [u8] {
        match self {
            TagFamily::Token => b"token",
            TagFamily::Record => b"record",
            TagFamily::DerivedNamespace => b"derived-namespace",
            TagFamily::DerivedPayload => b"derived-payload",
            TagFamily::SparseRecord => b"sparse-record",
        }
    }
}

/// The five `HMAC-SHA256` subkeys of a keyed database (`FIND-829`).
#[cfg(feature = "encryption")]
pub(crate) struct BlindKeys {
    token: ring::hmac::Key,
    record: ring::hmac::Key,
    derived_namespace: ring::hmac::Key,
    derived_payload: ring::hmac::Key,
    sparse_record: ring::hmac::Key,
}

#[cfg(feature = "encryption")]
impl BlindKeys {
    fn for_family(&self, family: TagFamily) -> &ring::hmac::Key {
        match family {
            TagFamily::Token => &self.token,
            TagFamily::Record => &self.record,
            TagFamily::DerivedNamespace => &self.derived_namespace,
            TagFamily::DerivedPayload => &self.derived_payload,
            TagFamily::SparseRecord => &self.sparse_record,
        }
    }
}

/// The key of the index blind tags — **the** mode switch of the index
/// (`FIND-829`).
///
/// `Unkeyed` is the historical layout, byte for byte: `SHA-256(domain ‖ value)`
/// truncated to 8 bytes. A plaintext database keeps it, so **no existing base
/// pays a rebuild** (the payload is already readable there, so blinding the
/// index would protect nothing).
///
/// `Blind` is chosen only for a database whose registry says the backend is
/// encrypted: `k_blind(family) = HKDF-SHA256(DEK(BackendKv), db_salt,
/// "vanta:index-blind:v1" ‖ family)` and `tag = HMAC-SHA256(k_blind, domain ‖
/// value)[..8]`. Rotating the **master key** re-wraps the DEK without changing
/// it, so the tags survive a rotation; rotating the **DEK** would invalidate
/// every tag and is forbidden by contract without a schema bump.
///
/// The value is passed by reference everywhere and never cloned: it is a
/// correctness **input**, not an optimisation — passing the wrong one writes a
/// keyless tag into a keyed index, and the only symptom is a query that returns
/// nothing (`FIND-830` `R1`).
pub(crate) enum TagKey {
    /// Base plana: los tags históricos sin clave (`SHA-256(domain‖v)[0..8]`).
    Unkeyed,
    /// Base cifrada: HMAC-SHA256 bajo cinco subclaves derivadas del DEK.
    #[cfg(feature = "encryption")]
    Blind(Box<BlindKeys>),
}

impl TagKey {
    /// Derive the keyed tag set from the backend DEK and the database salt.
    ///
    /// One HKDF extract + five expands, once per open — the hot path is a plain
    /// `HMAC`.
    #[cfg(feature = "encryption")]
    pub(crate) fn blind(dek: &[u8], db_salt: &[u8]) -> Result<Self> {
        let salt = ring::hkdf::Salt::new(ring::hkdf::HKDF_SHA256, db_salt);
        let prk = salt.extract(dek);
        let derive = |family: TagFamily| -> Result<ring::hmac::Key> {
            let info: [&[u8]; 2] = [BLIND_INFO_ROOT, family.info()];
            let okm = prk.expand(&info, ring::hkdf::HKDF_SHA256).map_err(|_| {
                Error::EncryptionKeyRequired {
                    artifact: "index-blind".to_string(),
                }
            })?;
            let mut subkey = [0u8; 32];
            okm.fill(&mut subkey)
                .map_err(|_| Error::EncryptionKeyRequired {
                    artifact: "index-blind".to_string(),
                })?;
            Ok(ring::hmac::Key::new(ring::hmac::HMAC_SHA256, &subkey))
        };
        Ok(TagKey::Blind(Box::new(BlindKeys {
            token: derive(TagFamily::Token)?,
            record: derive(TagFamily::Record)?,
            derived_namespace: derive(TagFamily::DerivedNamespace)?,
            derived_payload: derive(TagFamily::DerivedPayload)?,
            sparse_record: derive(TagFamily::SparseRecord)?,
        })))
    }

    /// Whether this database's index tags carry a key.
    pub(crate) fn is_keyed(&self) -> bool {
        !matches!(self, TagKey::Unkeyed)
    }

    /// The tag of `value` under `family`, with `domain` mixed into the message.
    fn tag(&self, family: TagFamily, domain: &[u8], value: &[u8]) -> [u8; BLIND_TAG_LEN] {
        #[cfg(feature = "encryption")]
        if let TagKey::Blind(keys) = self {
            let mut ctx = ring::hmac::Context::with_key(keys.for_family(family));
            ctx.update(domain);
            ctx.update(value);
            let tag = ctx.sign();
            let mut out = [0u8; BLIND_TAG_LEN];
            out.copy_from_slice(&tag.as_ref()[..BLIND_TAG_LEN]);
            return out;
        }
        // The unkeyed build never constructs a family: same bytes as `FIND-513`.
        let _ = family;
        blind_tag(domain, value)
    }

    /// Blind tag of a token (what the posting key carries instead of the token).
    pub(crate) fn token(&self, token: &str) -> [u8; BLIND_TAG_LEN] {
        self.tag(TagFamily::Token, TOKEN_TAG_DOMAIN, token.as_bytes())
    }

    /// Blind tag of a record key (postings, doc stats, term identity).
    pub(crate) fn record(&self, key: &str) -> [u8; BLIND_TAG_LEN] {
        self.tag(TagFamily::Record, RECORD_TAG_DOMAIN, key.as_bytes())
    }

    /// Blind tag of a record key in the derived namespace index.
    pub(crate) fn derived_namespace(&self, key: &str) -> [u8; BLIND_TAG_LEN] {
        self.tag(
            TagFamily::DerivedNamespace,
            NAMESPACE_INDEX_RECORD_DOMAIN,
            key.as_bytes(),
        )
    }

    /// Blind tag of a record key in the derived payload index.
    pub(crate) fn derived_payload(&self, key: &str) -> [u8; BLIND_TAG_LEN] {
        self.tag(
            TagFamily::DerivedPayload,
            PAYLOAD_INDEX_RECORD_DOMAIN,
            key.as_bytes(),
        )
    }

    /// Blind tag of a record key in the sparse posting index.
    pub(crate) fn sparse_record(&self, key: &str) -> [u8; BLIND_TAG_LEN] {
        self.tag(
            TagFamily::SparseRecord,
            SPARSE_RECORD_DOMAIN,
            key.as_bytes(),
        )
    }

    /// The internal-key marker of this mode.
    pub(crate) fn internal_prefix(&self) -> &'static [u8] {
        if self.is_keyed() {
            INTERNAL_PREFIX_KEYED
        } else {
            INTERNAL_PREFIX
        }
    }

    /// The text-index schema version of this mode.
    pub(crate) fn text_schema_version(&self) -> u32 {
        if self.is_keyed() {
            TEXT_INDEX_SCHEMA_VERSION + 1
        } else {
            TEXT_INDEX_SCHEMA_VERSION
        }
    }

    /// The derived-index schema version of this mode.
    pub(crate) fn derived_schema_version(&self) -> u32 {
        if self.is_keyed() {
            crate::sdk::serialization::DERIVED_INDEX_SCHEMA_VERSION + 1
        } else {
            crate::sdk::serialization::DERIVED_INDEX_SCHEMA_VERSION
        }
    }

    /// The sparse-index schema version of this mode.
    pub(crate) fn sparse_schema_version(&self) -> u32 {
        if self.is_keyed() {
            crate::sdk::serialization::SPARSE_INDEX_SCHEMA_VERSION + 1
        } else {
            crate::sdk::serialization::SPARSE_INDEX_SCHEMA_VERSION
        }
    }

    /// The sparse posting key prefix of this mode.
    pub(crate) fn sparse_key_prefix(&self) -> &'static [u8] {
        if self.is_keyed() {
            b"v3"
        } else {
            b"v2"
        }
    }
}

/// A blind tag: the first 8 bytes of `SHA-256(domain ‖ value)`.
///
/// `FIND-513`: the text-index keys used to carry the token and the record key
/// in clear, so `strings` read back the vocabulary and the document ids. The
/// tag hides both. Truncating to 64 bits bounds the collision risk at 2⁻⁶⁴ per
/// pair (declared residual); the tag is deterministic, so a lookup by
/// `(namespace, token)` still scans one contiguous prefix.
///
/// `FIND-830`: the same primitive backs the derived namespace/payload index and
/// the sparse postings, so it is `pub(crate)` — one construction, four key
/// families, and each family passes its own domain separator (a shared domain
/// would let an attacker join keys across partitions).
///
/// `FIND-829`: this is the **unkeyed** tag — the layout of every plaintext
/// database, byte for byte as before. A targeted dictionary attack can confirm
/// that a guessed word is indexed (`SECURITY.md` § Text index keys). The keyed
/// variant is [`TagKey::Blind`]: same tag shape, `HMAC-SHA256` under a subkey
/// derived from the backend DEK.
pub(crate) fn blind_tag(domain: &[u8], value: &[u8]) -> [u8; BLIND_TAG_LEN] {
    let mut hasher = Sha256::new();
    hasher.update(domain);
    hasher.update(value);
    let digest = hasher.finalize();
    let mut tag = [0u8; BLIND_TAG_LEN];
    tag.copy_from_slice(&digest[..BLIND_TAG_LEN]);
    tag
}

/// Specification for a text tokenizer implementation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextTokenizerSpec {
    /// Tokenizer name identifier.
    pub name: &'static str,
    /// Tokenizer version.
    pub version: u32,
}

impl Default for TextTokenizerSpec {
    fn default() -> Self {
        Self {
            name: TOKENIZER_NAME,
            version: TOKENIZER_VERSION,
        }
    }
}

#[cfg(feature = "advanced-tokenizer")]
impl TextTokenizerSpec {
    pub(crate) fn advanced() -> Self {
        Self {
            name: ADVANCED_TOKENIZER_NAME,
            version: ADVANCED_TOKENIZER_VERSION,
        }
    }
}

/// Specification for the text index schema and tokenizer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextIndexSpec {
    /// Schema version of the text index.
    pub schema_version: u32,
    /// Tokenizer specification.
    pub tokenizer: TextTokenizerSpec,
    /// Key format string for posting entries.
    pub key_format: &'static str,
}

impl Default for TextIndexSpec {
    fn default() -> Self {
        #[cfg(feature = "advanced-tokenizer")]
        let tokenizer = TextTokenizerSpec::advanced();
        #[cfg(not(feature = "advanced-tokenizer"))]
        let tokenizer = TextTokenizerSpec::default();

        Self {
            schema_version: TEXT_INDEX_SCHEMA_VERSION,
            tokenizer,
            key_format: KEY_FORMAT,
        }
    }
}

impl TextIndexSpec {
    /// The spec of the mode `tag_key` selects (`FIND-829`).
    ///
    /// `TagKey::Unkeyed` yields exactly [`TextIndexSpec::default`] — the layout
    /// of every existing plaintext database. A keyed database gets a new marker
    /// (`v5`) and a new `KEY_FORMAT`, so an index written in one mode is
    /// recognisable as stale in the other and never read as if it matched.
    pub(crate) fn current(tag_key: &TagKey) -> Self {
        let mut spec = Self::default();
        if tag_key.is_keyed() {
            spec.schema_version = tag_key.text_schema_version();
            spec.key_format = KEY_FORMAT_KEYED;
        }
        spec
    }
}

/// A posting entry linking a node ID to a token with term frequency and positions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct TextPosting {
    /// Node ID referenced by this posting.
    pub node_id: u128,
    /// Term frequency within the document.
    pub tf: u32,
    /// Positions of the token in the document.
    pub positions: Vec<u32>,
}

/// Document-level statistics for the text index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct TextDocStats {
    /// Node ID.
    pub node_id: u128,
    /// Total document length in tokens.
    pub doc_len: u32,
}

/// Term-level statistics for the text index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct TextTermStats {
    /// Document frequency (number of docs containing this term).
    pub df: u64,
}

/// Namespace-level statistics for the text index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct TextNamespaceStats {
    /// Total document count in the namespace.
    pub doc_count: u64,
    /// Sum of all document lengths in the namespace.
    pub total_doc_len: u64,
}

/// Token counts and positions extracted from a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TextRecordTerms {
    /// Token to count mapping.
    pub token_counts: BTreeMap<String, u32>,
    /// Token to positions mapping.
    pub token_positions: BTreeMap<String, Vec<u32>>,
    /// Total document length in tokens.
    pub doc_len: u32,
}

/// A query plan for text search containing terms and phrase groups.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TextQueryPlan {
    /// Unique terms to search.
    pub terms: BTreeSet<String>,
    /// Phrase groups (ordered sequences of terms).
    pub phrases: Vec<Vec<String>>,
}

/// Tokenize text using the default tokenizer specification.
#[allow(dead_code)]
pub(crate) fn tokenize(text: &str) -> Vec<String> {
    tokenize_with_spec(&TextTokenizerSpec::default(), text)
}

/// Tokenize text using a given tokenizer specification.
#[allow(dead_code)]
pub(crate) fn tokenize_with_spec(spec: &TextTokenizerSpec, text: &str) -> Vec<String> {
    #[cfg(feature = "advanced-tokenizer")]
    {
        if spec.name == ADVANCED_TOKENIZER_NAME {
            debug_assert_eq!(spec.version, ADVANCED_TOKENIZER_VERSION);
            return crate::tokenizer::tokenize_advanced_default(text);
        }
    }

    debug_assert_eq!(spec.name, TOKENIZER_NAME);
    debug_assert_eq!(spec.version, TOKENIZER_VERSION);

    const MAX_BASIC_TOKEN_BYTES: usize = 256;

    let mut tokens = Vec::new();
    let mut current = String::new();

    for ch in text.chars().flat_map(char::to_lowercase) {
        // EGO-04: Unicode alphanumeric — accented words stay whole
        // ("cuáles" not "cu"+"les"); punctuation still separates.
        if ch.is_alphanumeric() {
            current.push(ch);
        } else if !current.is_empty() {
            if current.len() <= MAX_BASIC_TOKEN_BYTES {
                tokens.push(std::mem::take(&mut current));
            } else {
                current.clear();
            }
        }
    }

    if !current.is_empty() && current.len() <= MAX_BASIC_TOKEN_BYTES {
        tokens.push(current);
    }

    tokens
}

/// Tokenize text and return counts per unique token.
///
/// `FIND-283`: the text is first projected by [`indexable_text`] (a JSON
/// object payload contributes only its declared content). This is the
/// record-index side; query callers use [`query_plan`].
pub(crate) fn token_counts(text: &str) -> BTreeMap<String, u32> {
    token_counts_with_config(text, None)
}

#[cfg(feature = "advanced-tokenizer")]
/// Tokenize text and return counts, with optional advanced tokenizer config.
pub(crate) fn token_counts_with_config(
    text: &str,
    config: Option<&AdvancedTokenizerConfig>,
) -> BTreeMap<String, u32> {
    // FIND-283: same projection as `record_terms_with_config`.
    let text = indexable_text(text);
    let mut counts = BTreeMap::new();
    let tokens = if let Some(cfg) = config {
        tokenize_advanced(text.as_ref(), cfg)
    } else {
        crate::tokenizer::tokenize_advanced_default(text.as_ref())
    };

    for token in tokens {
        counts
            .entry(token)
            .and_modify(|count: &mut u32| *count = count.saturating_add(1))
            .or_insert(1);
    }
    counts
}

#[cfg(not(feature = "advanced-tokenizer"))]
/// Tokenize text and return counts (simple path, no advanced tokenizer).
pub(crate) fn token_counts_with_config(text: &str, _config: Option<&()>) -> BTreeMap<String, u32> {
    // Simple token counting without advanced tokenizer support
    let mut counts = BTreeMap::new();
    let tokens = tokenize(indexable_text(text).as_ref());

    for token in tokens {
        counts
            .entry(token)
            .and_modify(|count: &mut u32| *count = count.saturating_add(1))
            .or_insert(1);
    }
    counts
}

/// Top-level JSON field that declares a payload's indexable content.
///
/// `FIND-283`: the memory layer stores each record as a JSON envelope
/// (`MemoryRecord`) whose text lives under `content`. Tokenizing the whole
/// envelope indexed keys, ids, timestamps and `null`s: structural tokens
/// became searchable postings and the extra length diluted the content terms
/// in BM25's length normalisation.
const CONTENT_FIELD: &str = "content";

/// The text `payload` contributes to the text index (`FIND-283`).
///
/// - Not a JSON object, no `content` field, or a `content` that is not a
///   non-empty string → the payload verbatim. That is the historical
///   behaviour, so every existing base and every plain-text payload indexes
///   byte-identically.
/// - A JSON object with a non-empty string `content` → that content only.
///
/// Pure by construction: the put side ([`record_terms`]) and the delete side
/// ([`unique_tokens`], via [`token_counts`]) derive the same tokens from the
/// stored payload, so no posting is ever orphaned. It decides only *what is
/// indexed*: the payload stays the record's read source, and
/// [`text_contains_query`] keeps matching the raw payload.
fn indexable_text(payload: &str) -> Cow<'_, str> {
    if !payload.trim_start().starts_with('{') {
        return Cow::Borrowed(payload);
    }
    let Ok(value) = serde_json::from_str::<serde_json::Value>(payload) else {
        return Cow::Borrowed(payload);
    };
    match value.get(CONTENT_FIELD) {
        Some(serde_json::Value::String(content)) if !content.trim().is_empty() => {
            Cow::Owned(content.clone())
        }
        _ => Cow::Borrowed(payload),
    }
}

/// Extract token counts, positions and doc length from a payload string.
pub(crate) fn record_terms(payload: &str) -> TextRecordTerms {
    record_terms_with_config(payload, None)
}

#[cfg(feature = "advanced-tokenizer")]
/// Extract record terms with optional advanced tokenizer config.
pub(crate) fn record_terms_with_config(
    payload: &str,
    config: Option<&AdvancedTokenizerConfig>,
) -> TextRecordTerms {
    // FIND-283: the index sees the declared content, never the whole envelope.
    let payload = indexable_text(payload);
    let tokens = if let Some(cfg) = config {
        tokenize_advanced(payload.as_ref(), cfg)
    } else {
        crate::tokenizer::tokenize_advanced_default(payload.as_ref())
    };
    let doc_len = tokens.len().min(u32::MAX as usize) as u32;
    let mut token_counts = BTreeMap::new();
    let mut token_positions: BTreeMap<String, Vec<u32>> = BTreeMap::new();
    for (position, token) in tokens.into_iter().enumerate() {
        token_counts
            .entry(token.clone())
            .and_modify(|count: &mut u32| *count = count.saturating_add(1))
            .or_insert(1);
        token_positions
            .entry(token)
            .or_default()
            .push(position.min(u32::MAX as usize) as u32);
    }
    TextRecordTerms {
        token_counts,
        token_positions,
        doc_len,
    }
}

/// Extract record terms reusing a prebuilt advanced analyzer.
///
/// Batch callers build the analyzer once with
/// [`crate::tokenizer::build_advanced_analyzer`] and reuse it here per record,
/// avoiding one stemming/stopwords pipeline build per tokenized payload.
/// Results are identical to [`record_terms_with_config`] with the same config.
#[cfg(feature = "advanced-tokenizer")]
pub(crate) fn record_terms_with_analyzer(
    analyzer: &mut crate::tokenizer::TextAnalyzer,
    payload: &str,
) -> TextRecordTerms {
    // FIND-283: same projection as `record_terms_with_config` (the analyzer
    // is only a reuse optimisation; the indexed text must not diverge).
    let payload = indexable_text(payload);
    let tokens = crate::tokenizer::tokenize_with_analyzer(analyzer, payload.as_ref());
    let doc_len = tokens.len().min(u32::MAX as usize) as u32;
    let mut token_counts = BTreeMap::new();
    let mut token_positions: BTreeMap<String, Vec<u32>> = BTreeMap::new();
    for (position, token) in tokens.into_iter().enumerate() {
        token_counts
            .entry(token.clone())
            .and_modify(|count: &mut u32| *count = count.saturating_add(1))
            .or_insert(1);
        token_positions
            .entry(token)
            .or_default()
            .push(position.min(u32::MAX as usize) as u32);
    }
    TextRecordTerms {
        token_counts,
        token_positions,
        doc_len,
    }
}
#[cfg(not(feature = "advanced-tokenizer"))]
pub(crate) fn record_terms_with_config(payload: &str, _config: Option<&()>) -> TextRecordTerms {
    // Simple record terms without advanced tokenizer support
    let tokens = tokenize(indexable_text(payload).as_ref());
    let mut token_counts = BTreeMap::new();
    let mut token_positions = BTreeMap::new();

    for (position, token) in (0_u32..).zip(tokens.iter()) {
        *token_counts.entry(token.clone()).or_insert(0) += 1;
        token_positions
            .entry(token.clone())
            .or_insert_with(Vec::new)
            .push(position);
    }

    TextRecordTerms {
        token_counts,
        token_positions,
        doc_len: tokens.len() as u32,
    }
}

/// Build a query plan (terms and phrases) from a search query string.
pub(crate) fn query_plan(query: &str) -> TextQueryPlan {
    query_plan_with_config(query, None)
}

/// Build a query plan with an optional advanced tokenizer config.
#[cfg(feature = "advanced-tokenizer")]
pub(crate) fn query_plan_with_config(
    query: &str,
    config: Option<&AdvancedTokenizerConfig>,
) -> TextQueryPlan {
    let mut terms = BTreeSet::new();
    let mut phrases = Vec::new();
    let mut outside = String::new();
    let mut quoted = String::new();
    let mut in_quote = false;

    for ch in query.chars() {
        if ch == '"' {
            if in_quote {
                // Phrase tokens MUST be index-aligned: postings are built with
                // the advanced tokenizer (stemming + stopword removal), so
                // lexical_search can only find candidates when phrase tokens
                // match posting keys. INV-009-B raw-text exactness is served by
                // `literal_query_plan` (see `text_contains_query`/snippets).
                let phrase = if let Some(cfg) = config {
                    tokenize_advanced(&quoted, cfg)
                } else {
                    crate::tokenizer::tokenize_advanced_default(&quoted)
                };
                if !phrase.is_empty() {
                    terms.extend(phrase.iter().cloned());
                    phrases.push(phrase);
                }
                quoted.clear();
                in_quote = false;
            } else {
                let outside_tokens = if let Some(cfg) = config {
                    tokenize_advanced(&outside, cfg)
                } else {
                    crate::tokenizer::tokenize_advanced_default(&outside)
                };
                terms.extend(outside_tokens);
                outside.clear();
                in_quote = true;
            }
        } else if in_quote {
            quoted.push(ch);
        } else {
            outside.push(ch);
        }
    }

    if in_quote {
        outside.push_str(&quoted);
    }
    let outside_tokens = if let Some(cfg) = config {
        tokenize_advanced(&outside, cfg)
    } else {
        crate::tokenizer::tokenize_advanced_default(&outside)
    };
    terms.extend(outside_tokens);

    TextQueryPlan { terms, phrases }
}

/// Build a query plan (simple path, no advanced tokenizer).
#[cfg(not(feature = "advanced-tokenizer"))]
pub(crate) fn query_plan_with_config(query: &str, _config: Option<&()>) -> TextQueryPlan {
    // Simple query plan without advanced tokenizer support
    let mut terms = BTreeSet::new();
    let mut phrases = Vec::new();
    let mut outside = String::new();
    let mut quoted = String::new();
    let mut in_quote = false;

    for ch in query.chars() {
        if ch == '"' {
            if in_quote {
                let phrase = tokenize(&quoted);
                if !phrase.is_empty() {
                    terms.extend(phrase.iter().cloned());
                    phrases.push(phrase);
                }
                quoted.clear();
                in_quote = false;
            } else {
                let outside_tokens = tokenize(&outside);
                terms.extend(outside_tokens);
                outside.clear();
                in_quote = true;
            }
        } else if in_quote {
            quoted.push(ch);
        } else {
            outside.push(ch);
        }
    }

    if in_quote {
        outside.push_str(&quoted);
    }
    let outside_tokens = tokenize(&outside);
    terms.extend(outside_tokens);

    TextQueryPlan { terms, phrases }
}

/// Return the set of unique tokens in text.
pub(crate) fn unique_tokens(text: &str) -> BTreeSet<String> {
    token_counts(text).into_keys().collect()
}

/// Build a query plan whose terms and phrases are tokenized LITERALLY
/// (whitespace split + lowercase, no stopword removal, no stemming).
///
/// This is the raw-text view of a query: phrase adjacency is exact on the raw
/// string, independent of how the index postings are keyed. Used by
/// `text_contains_query` and snippet phrase-highlighting (INV-009-B). Index
/// lookups must use `query_plan` instead, so tokens align with postings.
pub(crate) fn literal_query_plan(query: &str) -> TextQueryPlan {
    let mut terms = BTreeSet::new();
    let mut phrases = Vec::new();
    let mut outside = String::new();
    let mut quoted = String::new();
    let mut in_quote = false;

    for ch in query.chars() {
        if ch == '"' {
            if in_quote {
                let phrase: Vec<String> = quoted
                    .split_whitespace()
                    .map(|s| s.to_lowercase())
                    .collect();
                if !phrase.is_empty() {
                    terms.extend(phrase.iter().cloned());
                    phrases.push(phrase);
                }
                quoted.clear();
                in_quote = false;
            } else {
                let outside_tokens: Vec<String> = outside
                    .split_whitespace()
                    .map(|s| s.to_lowercase())
                    .collect();
                terms.extend(outside_tokens);
                outside.clear();
                in_quote = true;
            }
        } else if in_quote {
            quoted.push(ch);
        } else {
            outside.push(ch);
        }
    }

    if in_quote {
        outside.push_str(&quoted);
    }
    let outside_tokens: Vec<String> = outside
        .split_whitespace()
        .map(|s| s.to_lowercase())
        .collect();
    terms.extend(outside_tokens);

    TextQueryPlan { terms, phrases }
}

/// Return whether a raw `text` string contains every phrase of `query`.
///
/// Operates on the raw string: splits `text` into literal whitespace tokens
/// (no stopword removal, no stemming) and checks phrase adjacency against
/// those token positions via `sdk::search::phrase::text_positions_match_phrases`.
/// Used by the graph IQL `Condition::TextMatch` physical filter and by
/// snippet phrase-highlighting. An empty `query` yields `true`.
pub(crate) fn text_contains_query(text: &str, query: &str) -> bool {
    let plan = literal_query_plan(query);
    let tokens = literal_token_positions(text);
    // FIND-564 (QP-13): the query is an AND of terms AND phrases. The
    // phrase arm used to check ONLY `plan.phrases`, so `'"frase exacta"
    // suelto'` matched the phrase and ignored "suelto". Phrase tokens are
    // part of `terms` too (`literal_query_plan` extends both), so the term
    // check also covers their presence while the phrase check adds the
    // adjacency constraint. An empty `query` still yields `true` (both
    // `all` calls are vacuous).
    plan.terms.iter().all(|t| tokens.contains_key(t))
        && crate::sdk::search::phrase::text_positions_match_phrases(&tokens, &plan.phrases)
}

/// Literal whitespace tokenization of `text` into token -> positions map.
/// Lowercases (matching index tokenization) but does NOT remove stopwords or
/// stem — phrase adjacency must be exact per INV-009-B (non-goal D-4: no
/// tokenizer rewrite).
fn literal_token_positions(text: &str) -> BTreeMap<String, Vec<u32>> {
    let mut positions: BTreeMap<String, Vec<u32>> = BTreeMap::new();
    for (pos, token) in text.split_whitespace().enumerate() {
        positions
            .entry(token.to_lowercase())
            .or_default()
            .push(pos.min(u32::MAX as usize) as u32);
    }
    positions
}

/// Blind tag of a token (what the posting key carries instead of the token).
pub(crate) fn token_tag(tag_key: &TagKey, token: &str) -> [u8; BLIND_TAG_LEN] {
    tag_key.token(token)
}

/// Blind tag of a record key (what the posting/doc-stats keys carry instead
/// of the record key).
pub(crate) fn record_tag(tag_key: &TagKey, key: &str) -> [u8; BLIND_TAG_LEN] {
    tag_key.record(key)
}

/// Lowercase hex of a blind tag — the in-memory cache key of a token.
pub(crate) fn tag_hex(tag: &[u8]) -> String {
    let mut out = String::with_capacity(tag.len() * 2);
    for byte in tag {
        out.push(char::from_digit(u32::from(byte >> 4), 16).unwrap_or('0'));
        out.push(char::from_digit(u32::from(byte & 0x0f), 16).unwrap_or('0'));
    }
    out
}

/// Build a posting index key from namespace, token, and record key.
///
/// `FIND-513`: `namespace \0 tag8(token) tag8(key)` — the namespace stays in
/// clear (range scans and namespace purges need it), the token and the record
/// key travel only as blind tags.
pub(crate) fn posting_key(tag_key: &TagKey, namespace: &str, token: &str, key: &str) -> Vec<u8> {
    let mut index_key = Vec::with_capacity(namespace.len() + 1 + BLIND_TAG_LEN * 2);
    index_key.extend_from_slice(namespace.as_bytes());
    index_key.push(0);
    index_key.extend_from_slice(&token_tag(tag_key, token));
    index_key.extend_from_slice(&record_tag(tag_key, key));
    index_key
}

/// Build a posting prefix for scanning all entries of a namespace+token.
pub(crate) fn posting_prefix(tag_key: &TagKey, namespace: &str, token: &str) -> Vec<u8> {
    let mut prefix = Vec::with_capacity(namespace.len() + 1 + BLIND_TAG_LEN);
    prefix.extend_from_slice(namespace.as_bytes());
    prefix.push(0);
    prefix.extend_from_slice(&token_tag(tag_key, token));
    prefix
}

/// Build a posting prefix for scanning all tokens in a namespace.
pub(crate) fn posting_namespace_prefix(namespace: &str) -> Vec<u8> {
    let mut prefix = Vec::with_capacity(namespace.len() + 1);
    prefix.extend_from_slice(namespace.as_bytes());
    prefix.push(0);
    prefix
}

/// Extract the record tag from a posting key, given the already-built
/// namespace+token prefix. Zero-allocation: borrows from the index key.
pub(crate) fn posting_record_tag<'a>(prefix: &[u8], index_key: &'a [u8]) -> Option<&'a [u8]> {
    let tag = index_key.strip_prefix(prefix)?;
    (tag.len() == BLIND_TAG_LEN).then_some(tag)
}

/// Check whether a key belongs to an internal (stats) prefix.
///
/// Both markers are recognised (`FIND-829`): a `v4` entry left behind by an
/// older layout must still be classified — and counted as an unknown/stale
/// entry — instead of being read as a posting.
pub(crate) fn is_internal_key(key: &[u8]) -> bool {
    key.starts_with(INTERNAL_PREFIX) || key.starts_with(INTERNAL_PREFIX_KEYED)
}

/// Check whether a key is a term stats key.
pub(crate) fn is_term_stats_key(key: &[u8]) -> bool {
    is_internal_key(key) && internal_key_body(key).starts_with(TERM_STATS_TAG)
}

/// Check whether a key is a doc stats key.
pub(crate) fn is_doc_stats_key(key: &[u8]) -> bool {
    is_internal_key(key) && internal_key_body(key).starts_with(DOC_STATS_TAG)
}

/// Check whether a key is a namespace stats key.
pub(crate) fn is_namespace_stats_key(key: &[u8]) -> bool {
    is_internal_key(key) && internal_key_body(key).starts_with(NAMESPACE_STATS_TAG)
}

/// The bytes after whichever internal marker the key carries.
pub(crate) fn internal_key_body(key: &[u8]) -> &[u8] {
    if let Some(body) = key.strip_prefix(INTERNAL_PREFIX) {
        return body;
    }
    key.strip_prefix(INTERNAL_PREFIX_KEYED).unwrap_or(&[])
}

fn internal_key_prefix(tag_key: &TagKey, tag: &[u8]) -> Vec<u8> {
    let prefix_bytes = tag_key.internal_prefix();
    let mut prefix = Vec::with_capacity(prefix_bytes.len() + tag.len());
    prefix.extend_from_slice(prefix_bytes);
    prefix.extend_from_slice(tag);
    prefix
}

/// Build a prefix for scanning term stats entries in a namespace.
pub(crate) fn term_stats_prefix(tag_key: &TagKey, namespace: &str) -> Vec<u8> {
    let mut prefix = internal_key_prefix(tag_key, TERM_STATS_TAG);
    prefix.extend_from_slice(namespace.as_bytes());
    prefix.push(0);
    prefix
}

/// Build a prefix for scanning doc stats entries in a namespace.
pub(crate) fn doc_stats_prefix(tag_key: &TagKey, namespace: &str) -> Vec<u8> {
    let mut prefix = internal_key_prefix(tag_key, DOC_STATS_TAG);
    prefix.extend_from_slice(namespace.as_bytes());
    prefix.push(0);
    prefix
}

/// Check whether a text index key belongs to the given namespace.
pub(crate) fn text_index_key_belongs_to_namespace(
    tag_key: &TagKey,
    key: &[u8],
    namespace: &str,
) -> bool {
    if !is_internal_key(key) {
        return key.starts_with(&posting_namespace_prefix(namespace));
    }

    key.starts_with(&term_stats_prefix(tag_key, namespace))
        || key.starts_with(&doc_stats_prefix(tag_key, namespace))
        || key == namespace_stats_key(tag_key, namespace)
}

/// Build a term stats key for a given namespace and token.
///
/// `FIND-513`: the token is a blind tag — the term-stats partition used to
/// carry one cleartext word per entry, which is the vocabulary itself.
pub(crate) fn term_stats_key(tag_key: &TagKey, namespace: &str, token: &str) -> Vec<u8> {
    let prefix_bytes = tag_key.internal_prefix();
    let mut key = Vec::with_capacity(
        prefix_bytes.len() + TERM_STATS_TAG.len() + namespace.len() + 1 + BLIND_TAG_LEN,
    );
    key.extend_from_slice(prefix_bytes);
    key.extend_from_slice(TERM_STATS_TAG);
    key.extend_from_slice(namespace.as_bytes());
    key.push(0);
    key.extend_from_slice(&token_tag(tag_key, token));
    key
}

/// Build a doc stats key for a given namespace and record.
///
/// `FIND-513`: keyed by the blind tag of the record key, so BM25 resolves
/// `doc_len` from the tag the posting already carries — the record key never
/// leaves its own clear form.
pub(crate) fn doc_stats_key(tag_key: &TagKey, namespace: &str, key: &str) -> Vec<u8> {
    doc_stats_key_for_tag(tag_key, namespace, &record_tag(tag_key, key))
}

/// Build a doc stats key from an already-computed record tag.
pub(crate) fn doc_stats_key_for_tag(tag_key: &TagKey, namespace: &str, tag: &[u8]) -> Vec<u8> {
    let prefix_bytes = tag_key.internal_prefix();
    let mut index_key = Vec::with_capacity(
        prefix_bytes.len() + DOC_STATS_TAG.len() + namespace.len() + 1 + tag.len(),
    );
    index_key.extend_from_slice(prefix_bytes);
    index_key.extend_from_slice(DOC_STATS_TAG);
    index_key.extend_from_slice(namespace.as_bytes());
    index_key.push(0);
    index_key.extend_from_slice(tag);
    index_key
}

/// Build a namespace stats key for a given namespace.
pub(crate) fn namespace_stats_key(tag_key: &TagKey, namespace: &str) -> Vec<u8> {
    let prefix_bytes = tag_key.internal_prefix();
    let mut key =
        Vec::with_capacity(prefix_bytes.len() + NAMESPACE_STATS_TAG.len() + namespace.len());
    key.extend_from_slice(prefix_bytes);
    key.extend_from_slice(NAMESPACE_STATS_TAG);
    key.extend_from_slice(namespace.as_bytes());
    key
}

/// Count the number of tokens in a payload.
pub(crate) fn posting_count(payload: &str) -> u64 {
    token_counts(payload).len() as u64
}

/// Upper bound for a serialized text-index entry read from the KV store.
///
/// Mirrors the 128 MiB cap enforced on persisted payloads elsewhere in the
/// engine without introducing a cross-layer dependency on `storage::ops`.
/// Rejects oversized buffers before `postcard::from_bytes` can act on an
/// untrusted length prefix.
pub(crate) const MAX_TEXT_INDEX_ENTRY_BYTES: usize = 128 * 1024 * 1024;

fn serialize<T: Serialize>(value: &T) -> Result<Vec<u8>> {
    postcard::to_allocvec(value).map_err(Error::serialization)
}

fn deserialize<T: for<'de> Deserialize<'de>>(bytes: &[u8], label: &str) -> Result<T> {
    if bytes.len() > MAX_TEXT_INDEX_ENTRY_BYTES {
        return Err(Error::serialization(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!(
                "{label} payload of {} bytes exceeds {} byte cap",
                bytes.len(),
                MAX_TEXT_INDEX_ENTRY_BYTES
            ),
        )));
    }
    let val: T = postcard::from_bytes(bytes).map_err(|err| {
        Error::Serialization(Box::new(crate::error::SerdeMsgError::new(
            format!("{label} decode error: {err}"),
            err,
        )))
    })?;
    Ok(val)
}

/// Encode a posting entry into bytes.
pub(crate) fn posting_value(node_id: u128, tf: u32, positions: &[u32]) -> Result<Vec<u8>> {
    serialize(&TextPosting {
        node_id,
        tf,
        positions: positions.to_vec(),
    })
}

/// Decode posting bytes into a `TextPosting` struct.
pub(crate) fn decode_posting(bytes: &[u8]) -> Result<TextPosting> {
    deserialize(bytes, "text posting")
}

/// Encode doc stats into bytes.
pub(crate) fn doc_stats_value(node_id: u128, doc_len: u32) -> Result<Vec<u8>> {
    serialize(&TextDocStats { node_id, doc_len })
}

/// Decode doc stats bytes into a `TextDocStats` struct.
pub(crate) fn decode_doc_stats(bytes: &[u8]) -> Result<TextDocStats> {
    deserialize(bytes, "text doc stats")
}

/// Encode term stats into bytes.
pub(crate) fn term_stats_value(df: u64) -> Result<Vec<u8>> {
    serialize(&TextTermStats { df })
}

/// Decode term stats bytes into a `TextTermStats` struct.
pub(crate) fn decode_term_stats(bytes: &[u8]) -> Result<TextTermStats> {
    deserialize(bytes, "text term stats")
}

/// Encode namespace stats into bytes.
pub(crate) fn namespace_stats_value(doc_count: u64, total_doc_len: u64) -> Result<Vec<u8>> {
    serialize(&TextNamespaceStats {
        doc_count,
        total_doc_len,
    })
}

/// Decode namespace stats bytes into a `TextNamespaceStats` struct.
pub(crate) fn decode_namespace_stats(bytes: &[u8]) -> Result<TextNamespaceStats> {
    deserialize(bytes, "text namespace stats")
}

/// Build write operations to upsert a posting entry.
pub(crate) fn posting_put_ops(
    tag_key: &TagKey,
    namespace: &str,
    key: &str,
    payload: &str,
    node_id: u128,
) -> Result<Vec<BackendWriteOp>> {
    let terms = record_terms(payload);
    posting_ops_from_terms(tag_key, namespace, key, &terms, node_id)
}

/// Build posting write operations from precomputed record terms.
///
/// Batch callers that already tokenized via a reused analyzer avoid
/// re-tokenizing the payload here.
pub(crate) fn posting_ops_from_terms(
    tag_key: &TagKey,
    namespace: &str,
    key: &str,
    terms: &TextRecordTerms,
    node_id: u128,
) -> Result<Vec<BackendWriteOp>> {
    let token_positions = &terms.token_positions;
    terms
        .token_counts
        .iter()
        .map(|(token, tf)| {
            let positions = token_positions.get(token).map(Vec::as_slice).unwrap_or(&[]);
            Ok(BackendWriteOp::Put {
                partition: BackendPartition::TextIndex,
                key: posting_key(tag_key, namespace, token, key),
                value: posting_value(node_id, *tf, positions)?,
            })
        })
        .collect()
}

/// Build write operations to delete postings for a given record.
pub(crate) fn posting_delete_ops(
    tag_key: &TagKey,
    namespace: &str,
    key: &str,
    payload: &str,
) -> Vec<BackendWriteOp> {
    unique_tokens(payload)
        .into_iter()
        .map(|token| BackendWriteOp::Delete {
            partition: BackendPartition::TextIndex,
            key: posting_key(tag_key, namespace, &token, key),
        })
        .collect()
}

/// Build a write operation to upsert doc stats.
pub(crate) fn doc_stats_put_op(
    tag_key: &TagKey,
    namespace: &str,
    key: &str,
    payload: &str,
    node_id: u128,
) -> Result<BackendWriteOp> {
    let terms = record_terms(payload);
    doc_stats_op_from_terms(tag_key, namespace, key, terms.doc_len, node_id)
}

/// Build a write operation to upsert doc stats from a precomputed doc length.
///
/// Batch callers that already tokenized via a reused analyzer avoid
/// re-tokenizing the payload here.
pub(crate) fn doc_stats_op_from_terms(
    tag_key: &TagKey,
    namespace: &str,
    key: &str,
    doc_len: u32,
    node_id: u128,
) -> Result<BackendWriteOp> {
    Ok(BackendWriteOp::Put {
        partition: BackendPartition::TextIndex,
        key: doc_stats_key(tag_key, namespace, key),
        value: doc_stats_value(node_id, doc_len)?,
    })
}

/// Build a write operation to delete doc stats.
pub(crate) fn doc_stats_delete_op(tag_key: &TagKey, namespace: &str, key: &str) -> BackendWriteOp {
    BackendWriteOp::Delete {
        partition: BackendPartition::TextIndex,
        key: doc_stats_key(tag_key, namespace, key),
    }
}

/// Build a write operation to upsert term stats.
pub(crate) fn term_stats_put_op(
    tag_key: &TagKey,
    namespace: &str,
    token: &str,
    df: u64,
) -> Result<BackendWriteOp> {
    Ok(BackendWriteOp::Put {
        partition: BackendPartition::TextIndex,
        key: term_stats_key(tag_key, namespace, token),
        value: term_stats_value(df)?,
    })
}

/// Build a write operation to delete term stats.
pub(crate) fn term_stats_delete_op(
    tag_key: &TagKey,
    namespace: &str,
    token: &str,
) -> BackendWriteOp {
    BackendWriteOp::Delete {
        partition: BackendPartition::TextIndex,
        key: term_stats_key(tag_key, namespace, token),
    }
}

/// Build a write operation to upsert namespace stats.
pub(crate) fn namespace_stats_put_op(
    tag_key: &TagKey,
    namespace: &str,
    stats: &TextNamespaceStats,
) -> Result<BackendWriteOp> {
    Ok(BackendWriteOp::Put {
        partition: BackendPartition::TextIndex,
        key: namespace_stats_key(tag_key, namespace),
        value: namespace_stats_value(stats.doc_count, stats.total_doc_len)?,
    })
}

/// Build a write operation to delete namespace stats.
pub(crate) fn namespace_stats_delete_op(tag_key: &TagKey, namespace: &str) -> BackendWriteOp {
    BackendWriteOp::Delete {
        partition: BackendPartition::TextIndex,
        key: namespace_stats_key(tag_key, namespace),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The key handle of a plaintext database — the layout every existing base
    /// carries (`FIND-829`).
    fn unkeyed() -> TagKey {
        TagKey::Unkeyed
    }

    #[test]
    fn tokenization_is_lowercase_alnum() {
        let tokens = tokenize("Hello, VantaDB! Agent-42 memory.");
        assert_eq!(tokens, vec!["hello", "vantadb", "agent", "42", "memory"]);
    }

    #[test]
    fn tokenization_keeps_accented_words_whole_ego04() {
        // EGO-04 RED→GREEN: ASCII-only split "cuáles" into "cu"+"les".
        let tokens = tokenize("¿Cuáles son los principios?");
        assert!(tokens.contains(&"cuáles".to_string()), "got: {tokens:?}");
        assert!(
            tokens.contains(&"principios".to_string()),
            "got: {tokens:?}"
        );
        assert!(!tokens.iter().any(|t| t == "cu" || t == "les"));
    }

    #[test]
    fn posting_key_preserves_namespace_token_key_boundaries() {
        // FIND-513: `namespace \0 tag8(token) tag8(key)` — fixed width after
        // the namespace, so the token scans stay contiguous and unambiguous.
        let tk = unkeyed();
        let key = posting_key(&tk, "agent/main", "memory", "item-1");
        assert!(key.starts_with(b"agent/main\0"));
        assert_eq!(key.len(), "agent/main".len() + 1 + BLIND_TAG_LEN * 2);
        assert_eq!(
            &key["agent/main".len() + 1..][..BLIND_TAG_LEN],
            &token_tag(&tk, "memory")
        );
        assert_eq!(
            &key["agent/main".len() + 1 + BLIND_TAG_LEN..],
            &record_tag(&tk, "item-1")
        );
    }

    /// FIND-513: the posting key must NOT carry the token nor the record key
    /// in clear. The value is AEAD-sealed by the backend, but the key is not
    /// (`ADR-0057 §5.3`), so a cleartext key leaked the vocabulary, the
    /// document ids and the term→document relation to anyone running
    /// `strings` over the index.
    ///
    /// The guide still has to declare the residual limit (the tag is
    /// unkeyed: a dictionary attack can confirm a guessed word).
    #[test]
    fn posting_key_leak_is_declared_in_the_security_guide() {
        let tk = unkeyed();
        let key = posting_key(&tk, "agent/main", "memory", "item-1");

        assert!(
            !key.windows(b"memory".len()).any(|w| w == b"memory"),
            "the token must not be readable in the posting key: {key:?}"
        );
        assert!(
            !key.windows(b"item-1".len()).any(|w| w == b"item-1"),
            "the record key must not be readable in the posting key: {key:?}"
        );
        // Deterministic (a reopen must find the same entries) and token-scoped.
        assert_eq!(key, posting_key(&tk, "agent/main", "memory", "item-1"));
        assert_ne!(key, posting_key(&tk, "agent/main", "memori", "item-1"));
        assert_ne!(key, posting_key(&tk, "agent/main", "memory", "item-2"));

        // The scan prefix is exactly `key` minus the record tag.
        let prefix = posting_prefix(&tk, "agent/main", "memory");
        assert!(key.starts_with(&prefix));
        assert_eq!(
            posting_record_tag(&prefix, &key),
            Some(&record_tag(&tk, "item-1")[..])
        );
        assert_eq!(posting_record_tag(&prefix, &key[..key.len() - 1]), None);

        // The stats keys are blind too: one cleartext word per term-stats
        // entry was the vocabulary itself.
        for stats_key in [
            term_stats_key(&tk, "agent/main", "memory"),
            doc_stats_key(&tk, "agent/main", "item-1"),
        ] {
            assert!(
                !stats_key.windows(b"memory".len()).any(|w| w == b"memory")
                    && !stats_key.windows(b"item-1".len()).any(|w| w == b"item-1"),
                "stats key leaks a cleartext component: {stats_key:?}"
            );
        }

        let guide = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("docs/user/operations/SECURITY.md");
        let doc = std::fs::read_to_string(&guide)
            .unwrap_or_else(|e| panic!("cannot read {}: {e}", guide.display()));
        assert!(
            doc.contains("FIND-513"),
            "the text-index key limit must be declared in {} § Encryption at Rest",
            guide.display()
        );
    }

    /// `FIND-829` step 1: `TagKey::Unkeyed` must be **byte-identical** to the
    /// historical `SHA-256` tag for every family — that is what makes the
    /// change free for every existing plaintext database (no rebuild, no
    /// format change).
    #[test]
    fn f829_unkeyed_tag_is_byte_identical_to_the_historical_tag() {
        let tk = unkeyed();
        for (domain, value) in [
            (TOKEN_TAG_DOMAIN, &b"memory"[..]),
            (RECORD_TAG_DOMAIN, &b"item-1"[..]),
            (NAMESPACE_INDEX_RECORD_DOMAIN, &b"item-1"[..]),
            (PAYLOAD_INDEX_RECORD_DOMAIN, &b"item-1"[..]),
            (SPARSE_RECORD_DOMAIN, &b"item-1"[..]),
        ] {
            let expected = blind_tag(domain, value);
            let value = std::str::from_utf8(value).expect("utf8");
            let got = match domain {
                TOKEN_TAG_DOMAIN => tk.token(value),
                RECORD_TAG_DOMAIN => tk.record(value),
                NAMESPACE_INDEX_RECORD_DOMAIN => tk.derived_namespace(value),
                PAYLOAD_INDEX_RECORD_DOMAIN => tk.derived_payload(value),
                _ => tk.sparse_record(value),
            };
            assert_eq!(got, expected, "unkeyed tag drifted for domain {domain:?}");
        }
        assert!(!tk.is_keyed());
        assert_eq!(tk.text_schema_version(), TEXT_INDEX_SCHEMA_VERSION);
        assert_eq!(tk.internal_prefix(), b"\xffvanta_text_v4\0");
        assert_eq!(tk.sparse_key_prefix(), b"v2");
    }

    /// FIND-513: every text-index key carries the v4 marker, so an index
    /// written by the clear-key layout is recognisable as stale.
    #[test]
    fn text_index_keys_carry_the_v4_marker() {
        const V4: &[u8] = b"\xffvanta_text_v4\0";
        let tk = unkeyed();
        for key in [
            term_stats_key(&tk, "ns", "tok"),
            doc_stats_key(&tk, "ns", "key"),
            namespace_stats_key(&tk, "ns"),
        ] {
            assert!(key.starts_with(V4), "missing v4 marker: {key:?}");
        }
        assert!(!posting_key(&tk, "ns", "tok", "key").starts_with(b"\xff"));
    }

    #[test]
    fn token_counts_preserve_tf_and_unique_count() {
        let counts = token_counts("Alpha alpha beta");
        assert_eq!(counts.get("alpha"), Some(&2));
        assert_eq!(counts.get("beta"), Some(&1));
        assert_eq!(posting_count("Alpha alpha beta"), 2);
    }

    // ─── FIND-283: el text index indexa el contenido, no el ruido JSON ───

    /// The record envelope as the memory layer stores it (`MemoryRecord`
    /// JSON): the content under `content` plus structural fields that carry
    /// no recall signal. `noise` is a raw JSON value for `metadata`.
    fn record_payload(content: &str, noise: &str) -> String {
        format!(
            r#"{{"id":"m_1","content":"{content}","memory_type":"persona","priority":80,"scene_name":"ui-setup","metadata":{noise},"created_at":"2026-08-20T10:00:00Z","updated_at":"2026-08-20T10:00:00Z","version":1,"session_key":"sess-1","session_id":"","task_id":null,"team_id":null,"user_id":null,"agent_id":null,"vector":null,"heat":0,"superseded_by":null}}"#
        )
    }

    /// RED (FIND-283): the same content in a longer envelope must yield the
    /// same indexed terms. Today the whole JSON is tokenized, so every extra
    /// structural field changes `doc_len` (BM25 length normalisation) and so
    /// the score of the content terms, and structural tokens become
    /// searchable postings.
    #[test]
    fn f283_structural_noise_does_not_change_indexed_terms() {
        let quiet = record_payload("user prefers dark mode for the editor", "null");
        let noisy = record_payload(
            "user prefers dark mode for the editor",
            &format!(
                r#"{{"note":"{}","tags":["a","b"],"seen":12345}}"#,
                "lorem ipsum ".repeat(200)
            ),
        );
        assert_ne!(quiet, noisy, "the envelopes must differ in noise");
        assert_eq!(record_terms(&quiet), record_terms(&noisy));
        assert_eq!(unique_tokens(&quiet), unique_tokens(&noisy));
        assert_eq!(posting_count(&quiet), posting_count(&noisy));
    }

    /// RED (FIND-283): when the payload declares its content, only that
    /// content is indexed; the JSON keys and structural values are not.
    #[test]
    fn f283_content_field_is_the_indexed_text() {
        let payload = record_payload("dark mode", "null");
        let terms = record_terms(&payload);
        assert!(terms.token_counts.contains_key("dark"));
        assert!(terms.token_counts.contains_key("mode"));
        for structural in ["content", "session", "key", "null", "persona", "2026"] {
            assert!(
                !terms.token_counts.contains_key(structural),
                "structural token `{structural}` indexed: {:?}",
                terms.token_counts.keys().collect::<Vec<_>>()
            );
        }
        assert_eq!(terms.doc_len, 2);
    }

    /// Guard (FIND-283): a payload that is not a JSON object keeps indexing
    /// verbatim — plain text is not touched by the projection.
    #[test]
    fn f283_plain_text_payload_is_unchanged() {
        let payload = "hello world content";
        let terms = record_terms(payload);
        assert_eq!(terms.doc_len, 3);
        assert_eq!(terms.token_counts.len(), 3);
        assert!(terms.token_counts.contains_key("content"));
    }

    /// Guard (FIND-283): a JSON object without a `content` field keeps
    /// indexing verbatim (keys included) — the compat default.
    #[test]
    fn f283_json_without_content_is_unchanged() {
        let terms = record_terms(r#"{"session_key":"s1","status":"ok"}"#);
        assert!(terms.token_counts.contains_key("session"));
        assert!(terms.token_counts.contains_key("ok"));
    }

    /// Guard (FIND-283): a `content` that is not a non-empty string falls
    /// back to the whole payload (D38: the text arm never drops a record).
    #[test]
    fn f283_unusable_content_falls_back_to_the_payload() {
        for payload in [
            r#"{"content":{"nested":"value"},"session_key":"s1"}"#,
            r#"{"content":"   ","session_key":"s1"}"#,
            r#"{"content":null,"session_key":"s1"}"#,
        ] {
            let terms = record_terms(payload);
            assert!(
                terms.token_counts.contains_key("session"),
                "fallback lost the payload for {payload}"
            );
        }
    }

    /// Guard (FIND-283): the delete side derives exactly the postings the put
    /// side wrote — the same pure projection on both sides, so an update can
    /// never leave an orphan posting behind.
    #[test]
    fn f283_delete_removes_exactly_the_put_postings() {
        let tk = unkeyed();
        let payload = record_payload("dark mode", "null");
        let put_keys: BTreeSet<Vec<u8>> = posting_put_ops(&tk, "ns", "k", &payload, 1)
            .expect("posting ops")
            .into_iter()
            .filter_map(|op| match op {
                BackendWriteOp::Put { key, .. } => Some(key),
                BackendWriteOp::Delete { .. } => None,
            })
            .collect();
        let delete_keys: BTreeSet<Vec<u8>> = posting_delete_ops(&tk, "ns", "k", &payload)
            .into_iter()
            .filter_map(|op| match op {
                BackendWriteOp::Delete { key, .. } => Some(key),
                BackendWriteOp::Put { .. } => None,
            })
            .collect();
        assert!(!put_keys.is_empty());
        assert_eq!(put_keys, delete_keys);
    }

    /// Guard (FIND-283): `content` is indexed **decoded** (its string value),
    /// never as the escaped JSON sequence.
    #[test]
    fn f283_content_is_indexed_decoded() {
        let payload = r#"{"content":"caf\u00e9 \"x\"","session_key":"s1"}"#;
        let terms = record_terms(payload);
        // The decoded value is "café"; whether the tokenizer folds diacritics
        // depends on the feature set (the audit build folds to "cafe", the
        // default build keeps "café"), so the guard is the decoded prefix, not
        // the exact form.
        assert!(
            terms.token_counts.keys().any(|t| t.starts_with("caf")),
            "got: {:?}",
            terms.token_counts.keys().collect::<Vec<_>>()
        );
        assert!(terms.token_counts.contains_key("x"));
        assert!(
            !terms.token_counts.keys().any(|t| t.contains("u00e9")),
            "escaped sequence indexed: {:?}",
            terms.token_counts.keys().collect::<Vec<_>>()
        );
    }

    #[test]
    fn posting_value_stores_node_id_tf_and_positions() {
        let value = posting_value(42, 3, &[0, 2, 4]).expect("encode posting");
        let posting = decode_posting(&value).expect("decode posting");
        assert_eq!(posting.node_id, 42);
        assert_eq!(posting.tf, 3);
        assert_eq!(posting.positions, vec![0, 2, 4]);
    }

    #[test]
    fn decode_posting_rejects_oversized_payload_before_postcard() {
        let oversized = vec![0u8; MAX_TEXT_INDEX_ENTRY_BYTES + 1];
        let err = decode_posting(&oversized).unwrap_err();
        assert!(
            matches!(err, Error::Serialization(_)),
            "expected Serialization error, got {err:?}"
        );
        assert!(
            err.to_string().contains("exceeds"),
            "error should mention the byte cap, got: {err}"
        );
    }

    #[test]
    fn decode_posting_rejects_crafted_varint_length_prefix() {
        // Postcard varint-encodes u128/u32/usize: node_id=0 (1B), tf=1 (1B),
        // then a 10-byte oversized varint claiming a huge `positions` Vec.
        let mut crafted = vec![0u8, 1u8];
        crafted.extend_from_slice(&[0xFF; 10]);
        let err = decode_posting(&crafted).unwrap_err();
        assert!(
            matches!(err, Error::Serialization(_)),
            "expected Serialization error, got {err:?}"
        );
    }

    #[test]
    fn query_plan_extracts_phrases_and_terms() {
        let plan = query_plan(r#"alpha "beta gamma" delta"#);
        assert_eq!(
            plan.terms.into_iter().collect::<Vec<_>>(),
            vec!["alpha", "beta", "delta", "gamma"]
        );
        assert_eq!(plan.phrases, vec![vec!["beta", "gamma"]]);
    }

    // FIND-564 (QP-13): a quoted phrase must NOT swallow the loose terms —
    // `'"exact phrase" suelto'` requires BOTH the phrase and every term.
    // Before the fix the `else` arm checked only `plan.phrases`, so the loose
    // term was silently ignored.
    #[test]
    fn f564_text_contains_query_requires_terms_and_phrases() {
        // Phrase present + loose term present → match.
        assert!(text_contains_query(
            "the quick brown fox jumps",
            "\"quick brown\" fox"
        ));
        // Phrase present + loose term ABSENT → no match (the bug returned
        // true here: only the phrase was checked).
        assert!(!text_contains_query(
            "the quick brown fox jumps",
            "\"quick brown\" wolf"
        ));
        // Loose term present + phrase NOT adjacent → no match.
        assert!(!text_contains_query(
            "the brown quick fox jumps",
            "\"quick brown\" fox"
        ));
    }

    // FIND-564: the pure-phrase and pure-term arms keep their semantics —
    // the AND composition must not tighten or loosen either alone.
    #[test]
    fn f564_text_contains_query_pure_arms_unchanged() {
        // Phrase only: adjacency decides.
        assert!(text_contains_query(
            "the quick brown fox",
            "\"quick brown\""
        ));
        assert!(!text_contains_query(
            "the brown quick fox",
            "\"quick brown\""
        ));
        // Terms only: presence decides (order-free).
        assert!(text_contains_query("the brown quick fox", "quick fox"));
        assert!(!text_contains_query("the quick brown fox", "quick wolf"));
        // Empty query keeps the historical "match everything" contract.
        assert!(text_contains_query("anything", ""));
        assert!(text_contains_query("", ""));
    }

    #[cfg(feature = "advanced-tokenizer")]
    #[test]
    fn test_advanced_tokenizer_integration_record_terms() {
        let payload = "The quick brown fox jumps over the lazy dog";
        let terms = record_terms(payload);

        // Should tokenize with advanced features (stopwords removal, stemming)
        assert!(!terms.token_counts.is_empty());
        // With stopwords removal, should have fewer tokens than the full text
        assert!(terms.token_counts.len() < 9); // "The quick brown fox jumps over the lazy dog" has 9 words
    }

    #[cfg(feature = "advanced-tokenizer")]
    #[test]
    fn test_record_terms_with_analyzer_matches_record_terms() {
        // Reusing one analyzer across a batch must equal fresh builds.
        let mut analyzer = crate::tokenizer::build_advanced_analyzer(
            &crate::tokenizer::AdvancedTokenizerConfig::default(),
        );
        let payloads = [
            "The quick brown fox jumps over the lazy dog",
            "Café naïve résumé",
            "",
        ];
        for payload in payloads {
            let reused = record_terms_with_analyzer(&mut analyzer, payload);
            let fresh = record_terms(payload);
            assert_eq!(reused, fresh);
        }
    }

    #[cfg(feature = "advanced-tokenizer")]
    #[test]
    fn test_advanced_tokenizer_integration_query_plan() {
        let query = "The jumping fox runs quickly";
        let plan = query_plan(query);

        // Should tokenize query with advanced features
        assert!(!plan.terms.is_empty());
        // Stopwords like "the" should be removed
        assert!(!plan.terms.iter().any(|t| t == "the"));
    }

    #[cfg(feature = "advanced-tokenizer")]
    #[test]
    fn test_advanced_tokenizer_integration_token_counts() {
        let text = "The quick brown fox jumps over the lazy dog";
        let counts = token_counts(text);

        // Should have fewer tokens due to stopwords removal
        assert!(!counts.is_empty());
        assert!(counts.len() < 9);
    }

    #[cfg(feature = "advanced-tokenizer")]
    #[test]
    fn test_advanced_tokenizer_integration_unicode() {
        let text = "Café naïve résumé";
        let counts = token_counts(text);

        // Should handle Unicode with folding
        assert!(!counts.is_empty());
        // "café" should be folded to "cafe" or similar
        assert!(counts.keys().any(|k| k.contains("cafe")));
    }

    #[cfg(feature = "advanced-tokenizer")]
    #[test]
    fn test_token_counts_with_config_none() {
        let text = "The jumping fox runs quickly";

        // Test with None config (should use default)
        let counts = token_counts_with_config(text, None);

        assert!(!counts.is_empty());
    }

    #[cfg(feature = "advanced-tokenizer")]
    #[test]
    fn test_record_terms_with_config_none() {
        let payload = "The quick brown fox jumps over the lazy dog";

        // Test with None config (should use default)
        let terms = record_terms_with_config(payload, None);

        assert!(!terms.token_counts.is_empty());
    }

    #[cfg(feature = "advanced-tokenizer")]
    #[test]
    fn test_query_plan_with_config_none() {
        let query = "The jumping fox runs quickly";

        // Test with None config (should use default)
        let plan = query_plan_with_config(query, None);

        assert!(!plan.terms.is_empty());
    }

    #[test]
    fn spec_declares_phrase_ready_text_index_v3() {
        let spec = TextIndexSpec::default();
        #[cfg(feature = "advanced-tokenizer")]
        {
            assert_eq!(spec.schema_version, 6);
            assert_eq!(spec.tokenizer.name, "tantivy-multilingual");
            assert_eq!(spec.tokenizer.version, 1);
        }
        #[cfg(not(feature = "advanced-tokenizer"))]
        {
            assert_eq!(spec.schema_version, 5);
            assert_eq!(spec.tokenizer.name, "lowercase-alnum");
            assert_eq!(spec.tokenizer.version, 2);
        }
        assert_eq!(spec.key_format, KEY_FORMAT);
        assert_ne!(
            spec.key_format, "namespace\\0token\\0key",
            "the clear-key layout is v3; v4 keys are blind"
        );
    }
}
