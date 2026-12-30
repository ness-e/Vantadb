//! Search pagination + post-ranking selectors (WIRE-08).
//!
//! Owns the cursor token (keyset anchor + plan fingerprint), the score-range
//! filter, group-by selection, and the MMR wiring. Every `Embedded::search*`
//! entry point funnels through [`run_search_page`] so the request-level
//! options behave identically across bindings.
//!
//! # Cursor contract
//!
//! The token is an opaque JSON string carrying:
//! - a **plan fingerprint** (namespace, query vector/text/sparse, filters,
//!   metric, explain, superseded flag, valid-time params, confidence
//!   threshold, profile, range) — resuming with a different plan is rejected
//!   with a stable marker;
//! - the **rank offset** consumed so far (fetch-window budget);
//! - an **identity anchor** `(key, node_id)` — the last hit returned.
//!
//! Resume is **best-effort, not a snapshot**: a hit returned in a previous
//! page can be returned again (or skipped) when interleaved writes reorder its
//! rank across the anchor — BM25/IDF are recalculated corpus-wide on every
//! write, so the anchor's *position* can move. Guaranteed: writes that rank
//! **before** the anchor are never duplicated by the resumed page (the anchor
//! identity is skipped wherever it now sits), and deleting the anchor advances
//! from its former offset.
//!
//! This contract is the **accepted design**, not an open defect (FIND-183,
//! closed WONTFIX 2026-12-06). An exact cursor needs the identities already
//! returned, and the fetch window is `MAX_PAGE_WINDOW` = 10 000: up to ~400 KB
//! of JSON in the token, or a server-side session with TTL and invalidation on
//! write. A partial dedupe (e.g. a bloom filter over returned ids) trades
//! duplicates for false-positive omissions — one declared failure mode for
//! another.
//!
//! Tokens are session-scoped (fingerprint uses a process-local hasher) and
//! must never be persisted or parsed by clients.

use super::super::builder::Embedded;
use super::super::serialization::vector_types::{
    AbstentionReason, GroupByConfig, MemorySearchHit, MemorySearchPage, MemorySearchRequest,
    RangeFilter,
};
use super::super::serialization::{now_ms, validate_filter_metadata, validate_namespace};
use super::fusion::{EntityBoost, EntityBoostReport};
use super::mmr;
use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::hash::{Hash, Hasher};

/// Stable `Display` marker for malformed / mismatched search options.
pub const SEARCH_OPTIONS_MARKER: &str = "SEARCH_OPTIONS_INVALID";

/// Stable `Display` marker for an unusable continuation cursor.
pub const CURSOR_INVALID_MARKER: &str = "SEARCH_CURSOR_INVALID";

/// Current cursor token version.
const CURSOR_VERSION: u8 = 1;

/// Clamp a request-level count (`top_k` or the derived fetch window) to
/// [`MAX_K`](crate::config::MAX_K), warning when the request is cut so the
/// truncation is observable (ERR-022) — the SDK counterpart of `clamp_limit`
/// on the HTTP surface (`server::handlers`, VDB-05).
///
/// `MAX_K` is the same 10 000 the pagination loop already enforces through
/// [`MAX_PAGE_WINDOW`]: a larger `top_k` can only materialize a larger ranking
/// (`Vec::with_capacity(top_k)` in `vector.rs`) without ever returning more.
fn clamp_top_k(requested: usize) -> usize {
    let max = crate::config::MAX_K;
    if requested > max {
        tracing::warn!("top_k/window={requested} exceeds MAX_K={max}; clamping to {max} (VDB-05)");
    }
    requested.min(max)
}

/// Upper bound for the page fetch window (deep pages + interleaved writes).
///
/// ponytail: a hard ceiling instead of an unbounded scan; pages beyond it
/// return what fits (clients see a short page = last page). Raise it or add a
/// keyset-native arm budget if deep pagination ever shows up in a profile.
pub const MAX_PAGE_WINDOW: usize = 10_000;

#[derive(Debug, Serialize, Deserialize)]
struct CursorToken {
    v: u8,
    fp: u64,
    offset: usize,
    key: String,
    /// `u128` as decimal string (same convention as the JSON boundary).
    node_id: String,
}

struct Anchor {
    key: String,
    node_id: u128,
}

/// Boundary validation for the opt-in confidence threshold (ADR-046 §D2),
/// shared by `search` ([`validate_search_options`]) and `list`
/// (`sdk/api/namespaces.rs`) so both surfaces reject with the same stable
/// `SEARCH_OPTIONS_INVALID` marker. Out-of-range values are rejected — never
/// clamped.
pub(crate) fn validate_min_confidence(min_confidence: f32) -> Result<()> {
    if !min_confidence.is_finite() || !(0.0..=1.0).contains(&min_confidence) {
        return Err(Error::InvalidInput(format!(
            "{SEARCH_OPTIONS_MARKER}: min_confidence must be finite and within [0, 1]"
        )));
    }
    Ok(())
}

/// Validate the WIRE-08 request options at the boundary (dim/NaN-style checks
/// live here, never in the inner loop).
pub(crate) fn validate_search_options(request: &MemorySearchRequest) -> Result<()> {
    // FIND-535 (residual): metadata validation is a boundary check too —
    // every `top_k == 0` early return in the search pipeline runs *after*
    // this gate, so reserved/NUL filter keys must error here instead of
    // reporting a silent empty page. Namespace validation intentionally
    // lives in `run_search_page`: `search_multi` shares this helper but
    // ignores `request.namespace` by design.
    validate_filter_metadata(&request.filters)?;
    // FIND-535: query-vector finiteness is a boundary check too — the
    // `top_k == 0` early return in `run_search_page` runs *after* this gate,
    // so a NaN/Inf query must error here instead of reporting a silent empty
    // page. `search_impl` keeps its own copy for callers that bypass this
    // pipeline.
    crate::sdk::api::memory::validate_dense_vector_finiteness(&request.query_vector, "search")?;
    if let Some(ref sparse) = request.query_sparse {
        crate::sdk::api::memory::validate_sparse_vector_finiteness(sparse, "search")?;
    }
    if let Some(range) = &request.range {
        for (name, bound) in [
            ("min_score", range.min_score),
            ("max_score", range.max_score),
        ] {
            if let Some(value) = bound {
                if !value.is_finite() {
                    return Err(Error::InvalidInput(format!(
                        "{SEARCH_OPTIONS_MARKER}: range.{name} must be finite"
                    )));
                }
            }
        }
        if let (Some(min), Some(max)) = (range.min_score, range.max_score) {
            if min > max {
                return Err(Error::InvalidInput(format!(
                    "{SEARCH_OPTIONS_MARKER}: range.min_score ({min}) must be <= range.max_score ({max})"
                )));
            }
        }
    }
    if let Some(group_by) = &request.group_by {
        if group_by.field.trim().is_empty() {
            return Err(Error::InvalidInput(format!(
                "{SEARCH_OPTIONS_MARKER}: group_by.field must not be empty"
            )));
        }
        if group_by.group_size == 0 {
            return Err(Error::InvalidInput(format!(
                "{SEARCH_OPTIONS_MARKER}: group_by.group_size must be >= 1"
            )));
        }
    }
    if let Some(window) = &request.valid_window {
        // SCH-03: the query window is half-open `[from_ms, to_ms)`; an empty
        // or inverted window would silently match nothing (or everything).
        if window.from_ms >= window.to_ms {
            return Err(Error::InvalidInput(format!(
                "{SEARCH_OPTIONS_MARKER}: valid_window.from_ms ({}) must be < valid_window.to_ms ({})",
                window.from_ms, window.to_ms
            )));
        }
    }
    if let Some(min_confidence) = request.min_confidence {
        // SCH-04 (ADR-046 §D2): an out-of-range threshold would silently drop
        // (or keep) everything — reject at the boundary, never clamp (shared
        // helper with `list`; same stable marker on both surfaces).
        validate_min_confidence(min_confidence)?;
    }
    if let Some(mmr) = &request.mmr {
        if !(0.0..=1.0).contains(&mmr.lambda) {
            return Err(Error::InvalidInput(format!(
                "{SEARCH_OPTIONS_MARKER}: mmr.lambda must be within [0, 1]"
            )));
        }
        if let Some(0) = mmr.fetch_k {
            return Err(Error::InvalidInput(format!(
                "{SEARCH_OPTIONS_MARKER}: mmr.fetch_k must be >= 1"
            )));
        }
    }
    if request.cursor.is_some() {
        // MMR is set-dependent and group_by counts reset per request — paging
        // them would silently duplicate/skip hits, so they are rejected.
        if request.mmr.is_some() {
            return Err(Error::InvalidInput(format!(
                "{CURSOR_INVALID_MARKER}: cursor pagination is not supported with mmr"
            )));
        }
        if request.group_by.is_some() {
            return Err(Error::InvalidInput(format!(
                "{CURSOR_INVALID_MARKER}: cursor pagination is not supported with group_by"
            )));
        }
    }
    Ok(())
}

/// Plan fingerprint: identifies the request a cursor belongs to. Excludes
/// `top_k` (page size may vary between pages) and `cursor` itself.
pub(crate) fn plan_fingerprint(request: &MemorySearchRequest) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    request.namespace.hash(&mut hasher);
    request.text_query.hash(&mut hasher);
    for value in &request.query_vector {
        value.to_bits().hash(&mut hasher);
    }
    if let Some(sparse) = &request.query_sparse {
        for (dim, value) in sparse.0.iter() {
            dim.hash(&mut hasher);
            value.to_bits().hash(&mut hasher);
        }
    }
    // BTreeMap iteration is key-sorted → stable.
    for (field, value) in &request.filters {
        field.hash(&mut hasher);
        format!("{value:?}").hash(&mut hasher);
    }
    format!("{:?}", request.distance_metric).hash(&mut hasher);
    request.explain.hash(&mut hasher);
    request.exclude_superseded.hash(&mut hasher);
    // SCH-05 (ADR-046 §D5): the quarantine view is part of the plan identity —
    // a cursor from the default view must not continue over quarantined hits.
    request.include_quarantined.hash(&mut hasher);
    // SCH-04 (ADR-046 §D2): the confidence threshold is part of the plan
    // identity — a cursor from a different threshold must be rejected.
    request.min_confidence.map(f32::to_bits).hash(&mut hasher);
    // SCH-03: valid-time params are part of the plan identity.
    request.as_of_ms.hash(&mut hasher);
    if let Some(window) = &request.valid_window {
        window.from_ms.hash(&mut hasher);
        window.to_ms.hash(&mut hasher);
    }
    if let Some(profile) = &request.search_profile {
        format!("{profile:?}").hash(&mut hasher);
    }
    if let Some(range) = &request.range {
        range.min_score.map(f32::to_bits).hash(&mut hasher);
        range.max_score.map(f32::to_bits).hash(&mut hasher);
    }
    hasher.finish()
}

fn encode_cursor(request: &MemorySearchRequest, offset: usize, last: &MemorySearchHit) -> String {
    let token = CursorToken {
        v: CURSOR_VERSION,
        fp: plan_fingerprint(request),
        offset,
        key: last.record.key.clone(),
        node_id: last.record.node_id.to_string(),
    };
    // The token is opaque to clients; JSON keeps it dependency-free.
    serde_json::to_string(&token).unwrap_or_default()
}

fn decode_cursor(raw: &str) -> Result<CursorToken> {
    let token: CursorToken = serde_json::from_str(raw).map_err(|_| {
        Error::InvalidInput(format!(
            "{CURSOR_INVALID_MARKER}: cursor is not a valid continuation token"
        ))
    })?;
    if token.v != CURSOR_VERSION {
        return Err(Error::InvalidInput(format!(
            "{CURSOR_INVALID_MARKER}: unsupported cursor version {}",
            token.v
        )));
    }
    token.node_id.parse::<u128>().map_err(|_| {
        Error::InvalidInput(format!(
            "{CURSOR_INVALID_MARKER}: cursor carries an invalid node id"
        ))
    })?;
    Ok(token)
}

/// Index of the first hit strictly after the anchor **identity**
/// `(key, node_id)` in the current ranked list. Identity — not score — is the
/// anchor: BM25/IDF scores shift corpus-wide when a write lands, so a
/// score-anchored comparison would move the cursor and duplicate hits.
/// When the anchor record is gone (deleted between pages) the consumed
/// `fallback_offset` keeps the walk moving forward. Best-effort contract:
/// duplicates are also possible when interleaved writes reorder a
/// previously-returned hit across the anchor (see the module docs).
fn skip_past_anchor(hits: &[MemorySearchHit], anchor: &Anchor, fallback_offset: usize) -> usize {
    if let Some(index) = hits
        .iter()
        .position(|hit| hit.record.node_id == anchor.node_id && hit.record.key == anchor.key)
    {
        return index + 1;
    }
    fallback_offset.min(hits.len())
}

/// Keep hits whose score falls inside `[min_score, max_score]` (inclusive).
pub(crate) fn apply_range(hits: &mut Vec<MemorySearchHit>, range: &RangeFilter) {
    hits.retain(|hit| {
        range.min_score.is_none_or(|min| hit.score >= min)
            && range.max_score.is_none_or(|max| hit.score <= max)
    });
}

/// Canonical group key for a metadata value. Debug formatting is enough:
/// grouping is in-memory only and never persisted or compared cross-process.
fn group_key(value: Option<&crate::sdk::types::Value>) -> String {
    value.map(|value| format!("{value:?}")).unwrap_or_default()
}

/// Keep at most `group_size` hits per metadata value, in rank order, until
/// `top_k` hits were selected.
pub(crate) fn apply_group_by(
    hits: Vec<MemorySearchHit>,
    group_by: &GroupByConfig,
    top_k: usize,
) -> Vec<MemorySearchHit> {
    use std::collections::HashMap;
    let mut counts: HashMap<String, usize> = HashMap::new();
    let mut selected = Vec::new();
    for hit in hits {
        if selected.len() >= top_k {
            break;
        }
        let key = group_key(hit.record.metadata.get(&group_by.field));
        let count = counts.entry(key).or_insert(0);
        if *count < group_by.group_size {
            *count += 1;
            selected.push(hit);
        }
    }
    selected
}

/// Shared pipeline for every `search*` entry point.
pub(crate) fn run_search_page(
    db: &Embedded,
    request: MemorySearchRequest,
    method: Option<crate::index::IndexType>,
    boost: Option<&EntityBoost>,
) -> Result<(MemorySearchPage, EntityBoostReport)> {
    // FIND-535 (residual): namespace validation must run before the
    // `top_k == 0` early return — an invalid namespace errors instead of
    // reporting a silent empty page (it previously only ran inside
    // `search_impl`, unreachable at top_k = 0).
    validate_namespace(&request.namespace)?;
    validate_search_options(&request)?;
    // VDB-05: `top_k` is a public request field with no upper bound; the HTTP
    // surface clamps it (`clamp_limit`) but the SDK fed it straight to
    // `Vec::with_capacity(top_k)` (`vector.rs`) → a huge value aborts the
    // process instead of returning a page. This is the funnel every search
    // entry point shares, so the clamp lives here.
    let top_k = clamp_top_k(request.top_k);
    if top_k == 0 {
        return Ok((
            MemorySearchPage {
                hits: Vec::new(),
                next_cursor: None,
                abstained: false,
                abstention_reason: None,
            },
            EntityBoostReport::default(),
        ));
    }

    let cursor = request.cursor.as_deref().map(decode_cursor).transpose()?;
    if let Some(token) = &cursor {
        if token.fp != plan_fingerprint(&request) {
            return Err(Error::InvalidInput(format!(
                "{CURSOR_INVALID_MARKER}: cursor does not belong to this search request (plan fingerprint mismatch)"
            )));
        }
    }

    // Effective fetch window: deep pages need `offset + top_k` ranked hits;
    // MMR needs its candidate window. Everything downstream keeps using
    // `top_k` as the page size.
    let mut window = top_k;
    if let Some(mmr_cfg) = &request.mmr {
        window = window.max(mmr::resolve_fetch_k(top_k, mmr_cfg));
    }
    if let Some(token) = &cursor {
        window = window.max(token.offset.saturating_add(top_k));
    }
    // VDB-05: the window can also outgrow MAX_K (MMR fetch_k ≤
    // MAX_MMR_CANDIDATES, or a cursor offset) before it becomes
    // `effective.top_k` below; clamp it with the same ceiling.
    window = clamp_top_k(window);

    // Fetch → post-process → page. The window grows (doubling, bounded by
    // MAX_PAGE_WINDOW) when a selector can shorten the page below `top_k`
    // while the ranked list is not exhausted:
    // - cursor resume: writes interleaved *before* the anchor shift the window;
    // - `range.max_score`: the filter eats the head of the ranking, so the
    //   first `top_k` fetched hits may all fall outside the band;
    // - `group_by`: saturated groups skip candidates.
    // The PRE-selector ranked length distinguishes "list exhausted" from
    // "selector consumed the page".
    // SCH-05 (ADR-046 §D2): the config threshold is the abstention trigger —
    // it drops ranked hits below the bar and turns an emptied page into an
    // explicit `abstained` signal (never a silent empty page). Sanitized at
    // read (config is a trust boundary); `None` = OFF (default, zero change).
    let confidence_threshold = db
        .config
        .confidence_threshold
        .filter(|t| t.is_finite() && (0.0..=1.0).contains(t));

    let selectors_can_shorten = cursor.is_some()
        || request
            .range
            .as_ref()
            .is_some_and(|range| range.max_score.is_some())
        || request.group_by.is_some()
        || request.as_of_ms.is_some()
        || request.valid_window.is_some()
        // SCH-04: the confidence filter can shorten the page below `top_k`
        // (same reason as the temporal filters above).
        || request.min_confidence.is_some()
        // SCH-05: the default quarantine exclude and the configured threshold
        // can also shorten the page below `top_k`.
        || !request.include_quarantined
        || confidence_threshold.is_some();
    // SCH-03: the supersession reference is read ONCE per request at the
    // boundary — the retain predicates below stay pure `(record, ref)`.
    // Read lazily: the default path (flag off) must not touch the clock.
    let supersession_ref_ms = request.exclude_superseded.then(now_ms);
    // SCH-05: tracks whether the last (widest) fetch window had candidates and
    // every one of them was quarantined — the `all_quarantined` abstention
    // reason is decided on that state, not on the threshold filter.
    let mut all_candidates_quarantined;
    let (mut hits, boost_report) = loop {
        let mut effective = request.clone();
        effective.top_k = window;
        effective.cursor = None;
        let (mut fetched, report) = db.search_impl(effective, method, boost)?;
        let ranked_len = fetched.len();

        if !request.include_quarantined {
            // SCH-05 (ADR-046 §D5, MGR-13 §5.1): quarantined content is
            // excluded from default retrieval at final assembly — no index
            // change, ranking untouched (same position as `exclude_superseded`).
            let before = fetched.len();
            fetched.retain(|hit| hit.record.quarantined_at_ms.is_none());
            all_candidates_quarantined = before > 0 && fetched.is_empty();
        } else {
            all_candidates_quarantined = false;
        }

        if request.exclude_superseded {
            // ADR-028 + ADR-046 §D3-6 (SCH-03): drop superseded records and
            // records whose validity window already ended
            // (`invalid_at_ms <= now`) at final assembly — no index change.
            // `supersession_ref_ms` is `Some` whenever this branch runs.
            if let Some(ref_ms) = supersession_ref_ms {
                fetched.retain(|hit| {
                    hit.record.superseded_by.is_none()
                        && hit
                            .record
                            .invalid_at_ms
                            .is_none_or(|invalid| invalid > ref_ms)
                });
            }
        }
        if let Some(as_of_ms) = request.as_of_ms {
            // ADR-046 §D3 (SCH-03): valid-time point filter, final assembly.
            fetched.retain(|hit| hit.record.is_valid_at(as_of_ms));
        }
        if let Some(window) = &request.valid_window {
            // SCH-03: validity-window overlap filter, final assembly.
            fetched.retain(|hit| hit.record.validity_overlaps(window.from_ms, window.to_ms));
        }
        if request.as_of_ms.is_some() || request.valid_window.is_some() {
            // MGR-11: an explicit valid-time view ranks temporally. Among hits
            // with EQUAL score, the state that became valid most recently
            // leads (`valid_at_ms` desc) before the key tie-break. Ordinal
            // signal only: no weights, no decay, scores unchanged. The default
            // view (no temporal params) never reaches this branch.
            super::fusion::sort_hits_temporal(&mut fetched);
        }
        if let Some(min_confidence) = request.min_confidence {
            // SCH-04 (ADR-046 §D2): confidence threshold at final assembly —
            // no index change, ranking untouched (drops post-ranking only).
            fetched.retain(|hit| hit.record.confidence >= min_confidence);
        }
        if let Some(threshold) = confidence_threshold {
            // SCH-05 (ADR-046 §D2): the config threshold filters AND triggers
            // abstention when every candidate falls below it.
            fetched.retain(|hit| hit.record.confidence >= threshold);
        }
        if let Some(range) = &request.range {
            apply_range(&mut fetched, range);
        }
        if let Some(mmr_cfg) = &request.mmr {
            fetched = mmr::rerank(fetched, mmr_cfg, top_k);
        }
        if let Some(group_by) = &request.group_by {
            fetched = apply_group_by(fetched, group_by, top_k);
        }
        if let Some(token) = &cursor {
            let anchor = Anchor {
                key: token.key.clone(),
                node_id: token.node_id.parse().unwrap_or(u128::MAX),
            };
            let start = skip_past_anchor(&fetched, &anchor, token.offset);
            fetched.drain(..start.min(fetched.len()));
        }

        let page_full = fetched.len() >= top_k;
        let exhausted = ranked_len < window;
        if page_full || exhausted || window >= MAX_PAGE_WINDOW || !selectors_can_shorten {
            break (fetched, report);
        }
        window = window.saturating_mul(2).min(MAX_PAGE_WINDOW);
    };

    // SCH-05 (ADR-046 §D2): explicit abstention signal — only when a
    // threshold is configured (`None` = OFF keeps the historic empty page).
    // `AllQuarantined` distinguishes "isolated by decision" (every candidate
    // was quarantined and the default-exclude gate removed them) from
    // "no candidate reached the bar".
    let (abstained, abstention_reason) = if confidence_threshold.is_some() && hits.is_empty() {
        (
            true,
            Some(if all_candidates_quarantined {
                AbstentionReason::AllQuarantined
            } else {
                AbstentionReason::NoCandidatesAboveThreshold
            }),
        )
    } else {
        (false, None)
    };

    // Emit a cursor only when the page is full (a short page is the last page —
    // `MemoryListPage` convention).
    let next_offset = cursor
        .as_ref()
        .map(|token| token.offset)
        .unwrap_or_default();
    let full = hits.len() >= top_k;
    hits.truncate(top_k);
    let next_cursor = if full && request.mmr.is_none() && request.group_by.is_none() {
        hits.last()
            .map(|last| encode_cursor(&request, next_offset.saturating_add(hits.len()), last))
    } else {
        None
    };

    Ok((
        MemorySearchPage {
            hits,
            next_cursor,
            abstained,
            abstention_reason,
        },
        boost_report,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk::connect::connect;
    use crate::sdk::types::{MemoryInput, MemorySearchRequest};

    /// VDB-05: the clamp is exactly [`crate::config::MAX_K`] (not merely
    /// "some smaller number"). The end-to-end test
    /// (`test_search_top_k_is_clamped_to_max_k`) proves a huge `top_k` no
    /// longer aborts; this pins the value the SDK settles on.
    #[test]
    fn clamp_top_k_caps_at_max_k() {
        let max = crate::config::MAX_K;
        assert_eq!(clamp_top_k(max), max);
        assert_eq!(clamp_top_k(max + 1), max);
        assert_eq!(clamp_top_k(usize::MAX), max);
        assert_eq!(clamp_top_k(7), 7, "under the cap nothing changes");
    }

    fn setup() -> Embedded {
        connect(":memory:").expect("in-memory db open")
    }

    /// Insert a record and force an exact validity start (the same
    /// deterministic time-travel fixture the search tests use).
    fn put_with_valid_at(
        db: &Embedded,
        namespace: &str,
        key: &str,
        payload: &str,
        valid_at_ms: u64,
    ) {
        db.put(MemoryInput {
            namespace: namespace.into(),
            key: key.into(),
            payload: payload.into(),
            ..Default::default()
        })
        .expect("put");
        let mut record = db.get(namespace, key).expect("get").expect("record");
        record.valid_at_ms = valid_at_ms;
        db.put_record_exact(record).expect("put exact window");
    }

    /// MGR-11 measured slice: with equal relevance, the temporal view orders
    /// by `valid_at_ms` descending (the newer state first); the default view
    /// keeps the pre-existing `(score, key, node_id)` order untouched.
    #[test]
    fn temporal_view_orders_equal_scores_by_valid_at_desc() {
        let db = setup();
        put_with_valid_at(&db, "tv", "a", "same term", 1_000);
        put_with_valid_at(&db, "tv", "b", "same term", 2_000);

        let keys = |as_of: Option<u64>| -> Vec<String> {
            db.search(MemorySearchRequest {
                namespace: "tv".into(),
                text_query: Some("same".into()),
                top_k: 2,
                as_of_ms: as_of,
                ..Default::default()
            })
            .expect("search")
            .into_iter()
            .map(|hit| hit.record.key)
            .collect()
        };

        assert_eq!(
            keys(None),
            vec!["a", "b"],
            "default view: relevance ties keep the alphabetical order"
        );
        assert_eq!(
            keys(Some(2_500)),
            vec!["b", "a"],
            "temporal view: both valid at 2500, the newer state leads the tie"
        );

        // The window overlap view applies the same tie-break.
        let windowed: Vec<String> = db
            .search(MemorySearchRequest {
                namespace: "tv".into(),
                text_query: Some("same".into()),
                top_k: 2,
                valid_window: Some(crate::sdk::types::ValidWindow {
                    from_ms: 1_500,
                    to_ms: 2_500,
                }),
                ..Default::default()
            })
            .expect("search")
            .into_iter()
            .map(|hit| hit.record.key)
            .collect();
        assert_eq!(
            windowed,
            vec!["b", "a"],
            "valid_window shares the tie-break"
        );
    }
}
