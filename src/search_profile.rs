//! Neutral search-profile leaf (C2M3): breaks the `sdk ↔ planner` and
//! `sdk ↔ query` module cycles.
//!
//! `SearchProfileMode` / `SearchProfileConfig` were defined in
//! `sdk::types::search` while `query.rs`, `parser/grammar.rs` and `planner.rs`
//! imported them from `sdk` — and `sdk/search/*` called back into
//! `crate::planner::*`. This leaf owns the profile types plus the RRF /
//! candidate-budget constants so every consumer depends **downward** on a
//! module with zero intra-crate deps (std + serde only).
//!
//! Backward compatibility (BND-04): the old `crate::sdk::...` paths
//! (`SearchProfileConfig`, `SearchProfileMode`) stay alive as `pub use`
//! re-exports for one minor version. Cycle participants import from here
//! directly; `crate::planner::RRF_K` is intentionally NOT re-exported
//! (its sole consumer `api::scores` uses this leaf).

use serde::{Deserialize, Serialize};

/// Reciprocal Rank Fusion smoothing constant (standard literature value: 60).
pub const RRF_K: f32 = 60.0;

/// Multiplier applied to `top_k` to derive the per-arm candidate budget.
pub const CANDIDATE_MULTIPLIER: usize = 4;

/// Minimum candidates fetched per arm in hybrid mode.
pub const MIN_CANDIDATE_BUDGET: usize = 32;

/// Maximum candidates fetched per arm in hybrid mode (guards against
/// unbounded lexical scan at large `top_k`).
pub const MAX_CANDIDATE_BUDGET: usize = 256;

/// Modo de fusión híbrida para un [`SearchProfileConfig`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SearchProfileMode {
    /// Solo búsqueda BM25 lexical: ignora el vector denso y el sparse.
    Keyword,
    /// Solo búsqueda por similitud vectorial: ignora el texto (mantiene sparse si viene).
    Vector,
    /// Fusión híbrida completa (texto + vector + sparse según los inputs). Default.
    #[default]
    Hybrid,
}

/// Perfil de búsqueda configurable por request/namespace (MEM-01).
///
/// Los campos `None` delegan en las constantes core (`RRF_K`,
/// `hybrid_candidate_budget`) de `sdk::search::fusion`.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct SearchProfileConfig {
    /// Modo de búsqueda. Default: `Hybrid`.
    #[serde(default)]
    pub mode: SearchProfileMode,
    /// Parámetro `k` de fusión RRF. `None` usa `RRF_K` (60).
    #[serde(default)]
    pub rrf_k: Option<usize>,
    /// Presupuesto de candidatos por canal. `None` usa `hybrid_candidate_budget`.
    #[serde(default)]
    pub candidate_k: Option<usize>,
    /// Peso para la modalidad vectorial densa en fusión RRF. Default: `1.0`.
    #[serde(default)]
    pub dense_weight: Option<f32>,
    /// Peso para la modalidad léxica (BM25) en fusión RRF. Default: `1.0`.
    #[serde(default)]
    pub lexical_weight: Option<f32>,
    /// Peso para la modalidad sparse en fusión RRF. Default: `1.0`.
    #[serde(default)]
    pub sparse_weight: Option<f32>,
}

impl SearchProfileConfig {
    /// Devuelve el peso efectivo para búsqueda densa (fallback a 1.0 si <= 0.0 o no finito).
    pub fn dense_weight(&self) -> f32 {
        self.dense_weight
            .filter(|w| w.is_finite() && *w > 0.0)
            .unwrap_or(1.0)
    }

    /// Devuelve el peso efectivo para búsqueda léxica (fallback a 1.0 si <= 0.0 o no finito).
    pub fn lexical_weight(&self) -> f32 {
        self.lexical_weight
            .filter(|w| w.is_finite() && *w > 0.0)
            .unwrap_or(1.0)
    }

    /// Devuelve el peso efectivo para búsqueda sparse (fallback a 1.0 si <= 0.0 o no finito).
    pub fn sparse_weight(&self) -> f32 {
        self.sparse_weight
            .filter(|w| w.is_finite() && *w > 0.0)
            .unwrap_or(1.0)
    }
}

// ── Retrieval routing (FIND-122) ─────────────────────────────────────────
//
// The profile above is an EXPLICIT knob: `search_profile` decides the mode
// per request. The table below turns a query's shape into a mode so the SDK
// can pick one when the caller passes none. It is opt-in (the
// `VANTADB_SEARCH_ROUTER` flag read in `sdk::search::fusion::search_mode`)
// and the default stays `Hybrid` while the flag is off.

/// Maximum token count of a query still treated as a short keyword lookup.
const SHORT_QUERY_MAX_TOKENS: usize = 2;

/// Query-shape features read by [`route_search_mode`] (FIND-122).
///
/// Pure data: no I/O, no store access. [`QueryFeatures::from_query`] derives
/// them from the request text plus the presence of a dense query vector; a
/// caller holding richer signals (an entity dictionary, a language tag) can
/// build the struct directly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct QueryFeatures {
    /// Whitespace-separated tokens of the query (0 = no text at all).
    pub(crate) tokens: usize,
    /// The query carries a quoted phrase (`"multi word"`).
    pub(crate) quoted_phrase: bool,
    /// The query carries digits or a temporal word (dates, ids, `yesterday`) —
    /// both exact-token signals, so the field is a single bucket by design.
    pub(crate) numeric: bool,
    /// The query contains CJK characters.
    pub(crate) cjk: bool,
    /// The query carries an entity-like token (proper noun or acronym).
    pub(crate) entity: bool,
    /// The request carries a dense query vector (the vector arm exists).
    pub(crate) has_vector: bool,
}

impl QueryFeatures {
    /// Derive the features from the trimmed query text and the dense arm.
    pub(crate) fn from_query(text: Option<&str>, has_vector: bool) -> Self {
        let Some(text) = text else {
            return Self {
                has_vector,
                ..Self::default()
            };
        };
        Self {
            tokens: text.split_whitespace().count(),
            quoted_phrase: text.contains('"') || text.contains('“') || text.contains('”'),
            numeric: text.chars().any(|c| c.is_ascii_digit()) || contains_temporal_word(text),
            cjk: text.chars().any(is_cjk),
            entity: has_entity_like_token(text),
            has_vector,
        }
    }
}

/// Route a query's shape to a fusion mode (FIND-122).
///
/// Ordered rules, first match wins:
/// 1. no text → `Hybrid` (nothing to classify; the default).
/// 2. CJK → `Vector` when a dense arm exists, `Hybrid` otherwise. Terminal:
///    the lexical tokenizer splits on whitespace and CJK has none, so no
///    lexical-flavoured rule (phrase, numbers, short query) is trustworthy
///    there; without a dense arm the default degrades to text-only unchanged.
/// 3. quoted phrase, digits/temporal word, or entity-like token → `Keyword`:
///    exact adjacency (query-dsl R-1), exact numbers and entity names are
///    lexical guarantees the dense arm does not honour.
/// 4. at most [`SHORT_QUERY_MAX_TOKENS`] tokens → `Keyword`: a short lookup is
///    precision-first (BM25 term match), where dense neighbours add noise.
/// 5. otherwise → `Hybrid` (natural-language intent: both channels).
pub(crate) fn route_search_mode(features: QueryFeatures) -> SearchProfileMode {
    if features.tokens == 0 {
        return SearchProfileMode::Hybrid;
    }
    if features.cjk {
        return if features.has_vector {
            SearchProfileMode::Vector
        } else {
            SearchProfileMode::Hybrid
        };
    }
    if features.quoted_phrase || features.numeric || features.entity {
        return SearchProfileMode::Keyword;
    }
    if features.tokens <= SHORT_QUERY_MAX_TOKENS {
        return SearchProfileMode::Keyword;
    }
    SearchProfileMode::Hybrid
}

/// CJK code points: the scripts the whitespace tokenizer cannot segment.
fn is_cjk(c: char) -> bool {
    matches!(
        c as u32,
        0x1100..=0x11FF        // hangul jamo
            | 0x2E80..=0x2EFF  // CJK radicals
            | 0x3000..=0x303F // CJK punctuation (incl. ideographic space)
            | 0x3040..=0x30FF // hiragana + katakana
            | 0x31F0..=0x31FF // katakana phonetic extensions
            | 0x3400..=0x4DBF // CJK extension A
            | 0x4E00..=0x9FFF // CJK unified ideographs
            | 0xAC00..=0xD7AF // hangul syllables
            | 0xF900..=0xFAFF // CJK compatibility ideographs
            | 0xFF00..=0xFFEF // fullwidth forms
            | 0x20000..=0x2FA1F // CJK extensions B+
    )
}

/// Temporal words that carry no digit (`yesterday`, `ayer`, ...).
///
/// Matched with ASCII case folding (core-engine style): lowercase forms match,
/// an uppercase non-ASCII form (`MAÑANA`) does not.
const TEMPORAL_WORDS: &[&str] = &["yesterday", "today", "tomorrow", "ayer", "hoy", "mañana"];

/// `true` when any whitespace token is a temporal word (punctuation trimmed).
fn contains_temporal_word(text: &str) -> bool {
    text.split_whitespace().any(|word| {
        let word = word.trim_matches(|c: char| !c.is_alphanumeric());
        TEMPORAL_WORDS
            .iter()
            .any(|temporal| word.eq_ignore_ascii_case(temporal))
    })
}

/// `true` when the text has an entity-like token: a non-initial capitalised
/// word (`Paris`) or any word with an inner capital (`VantaDB`, `HTTP`).
///
/// ponytail: proper-noun proxy, not entity recognition. Ceiling + upgrade
/// path: a caller with an entity dictionary builds [`QueryFeatures`] directly.
fn has_entity_like_token(text: &str) -> bool {
    text.split_whitespace().enumerate().any(|(index, word)| {
        let mut chars = word.chars();
        let initial_upper = chars.next().is_some_and(char::is_uppercase);
        let inner_upper = chars.any(char::is_uppercase);
        inner_upper || (index > 0 && initial_upper)
    })
}

#[cfg(test)]
mod router_tests {
    use super::*;

    /// Route straight from features: the table is pure over the struct.
    fn route(features: QueryFeatures) -> SearchProfileMode {
        route_search_mode(features)
    }

    #[test]
    fn default_mode_is_hybrid() {
        assert_eq!(SearchProfileMode::default(), SearchProfileMode::Hybrid);
    }

    #[test]
    fn no_text_keeps_the_hybrid_default() {
        assert_eq!(
            route(QueryFeatures::from_query(None, true)),
            SearchProfileMode::Hybrid
        );
        assert_eq!(
            route(QueryFeatures::from_query(Some("   "), true)),
            SearchProfileMode::Hybrid
        );
    }

    #[test]
    fn quoted_phrase_routes_keyword() {
        let features = QueryFeatures::from_query(Some("\"exact adjacency matters\""), true);
        assert!(features.quoted_phrase);
        assert_eq!(route(features), SearchProfileMode::Keyword);
    }

    #[test]
    fn numeric_query_routes_keyword() {
        let features = QueryFeatures::from_query(Some("record 42 checksum"), true);
        assert!(features.numeric);
        assert_eq!(route(features), SearchProfileMode::Keyword);
    }

    #[test]
    fn temporal_word_routes_keyword() {
        let features = QueryFeatures::from_query(Some("what did we decide yesterday"), true);
        assert!(features.numeric);
        assert_eq!(route(features), SearchProfileMode::Keyword);
    }

    #[test]
    fn cjk_with_vector_routes_vector() {
        let features = QueryFeatures::from_query(Some("数据库搜索"), true);
        assert!(features.cjk);
        assert_eq!(route(features), SearchProfileMode::Vector);
    }

    #[test]
    fn cjk_without_vector_keeps_hybrid() {
        // No dense arm: routing to Vector would null the only channel (text)
        // and return zero results.
        let features = QueryFeatures::from_query(Some("数据库搜索"), false);
        assert!(features.cjk);
        assert_eq!(route(features), SearchProfileMode::Hybrid);
    }

    #[test]
    fn entity_like_token_routes_keyword() {
        let features = QueryFeatures::from_query(Some("where is VantaDB installed"), true);
        assert!(features.entity);
        assert_eq!(route(features), SearchProfileMode::Keyword);
    }

    #[test]
    fn sentence_initial_capital_is_not_an_entity() {
        let features = QueryFeatures::from_query(Some("The cat sat on the mat"), false);
        assert!(
            !features.entity,
            "capitalising the first word is grammar, not an entity"
        );
    }

    #[test]
    fn short_query_routes_keyword() {
        let features = QueryFeatures::from_query(Some("wal fsync"), true);
        assert_eq!(features.tokens, 2);
        assert!(!features.quoted_phrase && !features.numeric && !features.cjk && !features.entity);
        assert_eq!(route(features), SearchProfileMode::Keyword);
    }

    #[test]
    fn natural_language_query_keeps_hybrid() {
        let features = QueryFeatures::from_query(
            Some("how does the storage engine handle concurrent writes"),
            true,
        );
        assert_eq!(route(features), SearchProfileMode::Hybrid);
    }

    #[test]
    fn table_order_cjk_beats_exact_match_signals() {
        // A CJK query with a quoted phrase still routes Vector when the dense
        // arm exists: the lexical tokenizer cannot segment CJK, so the
        // exact-adjacency guarantee is unreachable there.
        let features = QueryFeatures {
            quoted_phrase: true,
            ..QueryFeatures::from_query(Some("数据库"), true)
        };
        assert_eq!(route(features), SearchProfileMode::Vector);
    }

    #[test]
    fn closing_typographic_quote_is_a_phrase() {
        let features = QueryFeatures::from_query(Some("hello”"), false);
        assert!(
            features.quoted_phrase,
            "a closing typographic quote still signals a phrase"
        );
    }

    #[test]
    fn fullwidth_cjk_punctuation_counts_as_cjk() {
        let features = QueryFeatures::from_query(Some("。ＡＢＣ"), true);
        assert!(
            features.cjk,
            "CJK punctuation and fullwidth forms carry no whitespace to split on"
        );
        assert_eq!(route(features), SearchProfileMode::Vector);
    }
}
