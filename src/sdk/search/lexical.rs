use super::super::builder::Embedded;
use super::super::serialization::{record_from_node, relational_passes_memory_gate};
use super::super::types::*;
use super::phrase;
use super::text_index;
use crate::backend::BackendPartition;
use crate::error::{ChainedError, Error, Result};
use crate::node::{FilterBitset, UnifiedNode};
use crate::storage::engine::probe as hydration_probe;
use ahash::AHashMap;
use std::collections::BTreeMap;
use std::collections::HashMap;
use std::sync::OnceLock;
use web_time::Instant;

/// Per-query stage timings for the lexical leg, on stderr, when
/// `VANTA_TEXT_PROFILE` is set (`FIND-668`).
///
/// "It is the posting scan" is an inference until the stages are separated: the
/// call that returns the iterator already materializes every entry (the backend
/// collects the prefix eagerly), while the loop pays decode + BM25 + the score
/// accumulator. This prints both, plus the doc-stats pass and the hydration
/// window, so a change is chosen against a number instead of a guess (Regla 9).
///
/// Disabled cost: one `OnceLock` read per query — the timestamps themselves are
/// taken only when the flag is on.
fn text_profile_enabled() -> bool {
    static FLAG: OnceLock<bool> = OnceLock::new();
    *FLAG.get_or_init(|| std::env::var_os("VANTA_TEXT_PROFILE").is_some())
}

/// Accumulated nanoseconds per lexical stage (see [`text_profile_enabled`]).
#[derive(Default)]
struct TextProfile {
    ns_stats: u64,
    doc_stats: u64,
    postings_scan: u64,
    postings_loop: u64,
    hydrate: u64,
    postings: u64,
}

impl TextProfile {
    /// Accumulate one stage, or nothing when profiling is off.
    fn add(slot: &mut u64, started: Option<Instant>) {
        if let Some(started) = started {
            *slot = slot.saturating_add(started.elapsed().as_nanos() as u64);
        }
    }

    fn report(&self, total: Instant) {
        // FIND-932: the hydration split, per leg call, snapped and reset so the
        // line always describes the query that just ran.
        let p = crate::storage::engine::probe::take();
        eprintln!(
            "LEXPROF ns_us={} docstats_us={} scan_us={} loop_us={} hydrate_us={} total_us={} postings={}",
            self.ns_stats / 1_000,
            self.doc_stats / 1_000,
            self.postings_scan / 1_000,
            self.postings_loop / 1_000,
            self.hydrate / 1_000,
            total.elapsed().as_nanos() as u64 / 1_000,
            self.postings,
        );
        eprintln!(
            "HYDRPROF ids={} cache_hits={} backend_ids={} hydrated={} records={} kept={} gated={} \
             fetch_us={} record_us={} gate_us={} | get_many: cache_us={} backend_us={} \
             payload_us={} vector_us={} assemble_us={} bookkeeping_us={} coaccess_us={} \
             | record: fields_us={} reserved_us={}",
            p.ids,
            p.cache_hits,
            p.backend_ids,
            p.hydrated,
            p.records,
            p.kept,
            p.gated,
            p.fetch_us,
            p.record_us,
            p.filter_us,
            p.cache_us,
            p.backend_us,
            p.payload_us,
            p.vector_us,
            p.assemble_us,
            p.bookkeeping_us,
            p.coaccess_us,
            p.fields_us,
            p.reserved_us,
        );
        // The split must add up: pieces are printed against the call they live in
        // and the residual is named, never absorbed (FIND-932).
        let get_many_pieces = p.cache_us
            + p.backend_us
            + p.payload_us
            + p.vector_us
            + p.assemble_us
            + p.bookkeeping_us
            + p.coaccess_us;
        let record_pieces = p.fields_us + p.reserved_us;
        eprintln!(
            "HYDRSUM get_many: fetch_us={} pieces_us={} residual_us={} · record: call_us={} \
             pieces_us={} residual_us={}",
            p.fetch_us,
            get_many_pieces,
            p.fetch_us.saturating_sub(get_many_pieces),
            p.record_us,
            record_pieces,
            p.record_us.saturating_sub(record_pieces),
        );
    }
}

impl Embedded {
    pub(super) fn lexical_search(
        &self,
        namespace: &str,
        query_text: &str,
        filters: &MemoryMetadata,
        top_k: usize,
    ) -> Result<Vec<MemorySearchHit>> {
        let started = Instant::now();
        let profile_on = text_profile_enabled();
        let mut profile = TextProfile::default();
        // FIND-932: drop whatever a previous caller accumulated, so the hydration
        // split reported at the end is this leg's own work.
        if profile_on {
            let _ = hydration_probe::take();
        }
        let engine = self.engine_handle()?;
        text_index::ensure_text_index_query_ready(&engine)?;

        // FIND-1007: a request that searches nothing publishes no latency
        // sample. These two returns used to publish a literal `0` ms — a reading
        // that never happened, and indistinguishable in any percentile from a
        // real sub-millisecond query.
        if top_k == 0 {
            return Ok(Vec::new());
        }

        let query_plan = crate::text_index::query_plan(query_text);
        if query_plan.terms.is_empty() {
            return Ok(Vec::new());
        }

        let ns_stats_started = profile_on.then(Instant::now);
        let Some(namespace_stats) = Self::load_text_namespace_stats(&engine, namespace)? else {
            crate::metrics::record_text_lexical_query_measured(started.elapsed(), 0);
            return Ok(Vec::new());
        };
        TextProfile::add(&mut profile.ns_stats, ns_stats_started);
        if namespace_stats.doc_count == 0 {
            crate::metrics::record_text_lexical_query_measured(started.elapsed(), 0);
            return Ok(Vec::new());
        }

        let doc_count = namespace_stats.doc_count as f32;
        let avg_doc_len = if namespace_stats.total_doc_len == 0 {
            1.0
        } else {
            namespace_stats.total_doc_len as f32 / doc_count
        };
        let mut scores: AHashMap<u128, f32> = AHashMap::new();
        // Positions are only needed to check phrase membership; a term-only
        // query never reads them, so 10 000 matching docs do not build 10 000
        // position maps for nothing.
        let needs_positions = !query_plan.phrases.is_empty();
        // FIND-668: a phrase query needs the posting positions, which the
        // scored-list cache does not carry — the cached path is terms only.
        // Phrases are rare; they keep the scan-and-decode path.
        let cache_term_scores = !needs_positions;
        let mut candidate_positions: BTreeMap<u128, BTreeMap<&str, Vec<u32>>> = BTreeMap::new();
        // FIND-513: the posting key carries the blind tag of the record key,
        // not the record key — doc-stats are looked up by that tag.
        let mut doc_stats_cache: HashMap<Vec<u8>, crate::text_index::TextDocStats> = HashMap::new();
        // FIND-668: a term that matches a large share of the namespace turns
        // the per-document doc-stats point reads into a single prefix scan
        // (`load_text_doc_stats_map`). Below the threshold the point reads are
        // cheaper, so the map stays empty.
        let mut doc_stats_map: Option<HashMap<Vec<u8>, crate::text_index::TextDocStats>> = None;
        let mut candidates_scored = 0u64;

        for token in &query_plan.terms {
            let Some(term_stats) = Self::load_text_term_stats(&engine, namespace, token)? else {
                continue;
            };
            if term_stats.df == 0 {
                continue;
            }

            // FIND-668: a repeated term is answered from its scored list. The
            // scan, the decode and the doc-stats pass are all fixed work per
            // posting, and none of it depends on the query.
            let cache_key = cache_term_scores.then(|| {
                (
                    namespace.to_string(),
                    crate::text_index::tag_hex(&crate::text_index::token_tag(
                        engine.tag_key(),
                        token,
                    )),
                )
            });
            if let Some(list) = cache_key
                .as_ref()
                .and_then(|key| engine.cache.cached_scored_postings(key))
            {
                for (node_id, contribution) in list.iter() {
                    scores
                        .entry(*node_id)
                        .and_modify(|score| *score += *contribution)
                        .or_insert(*contribution);
                }
                candidates_scored = candidates_scored.saturating_add(list.len() as u64);
                profile.postings = candidates_scored;
                continue;
            }
            // Sampled before the scan: if a write lands meanwhile the next
            // lookup sees a newer generation and rebuilds — never a wrong list.
            let cacheable = cache_key
                .as_ref()
                .map(|_| engine.cache.caches_scored_postings(term_stats.df));
            let generation = cache_key
                .as_ref()
                .map(|_| engine.cache.text_index_generation());
            let mut cache_build: Option<Vec<(u128, f32)>> = match cacheable {
                Some(true) => Some(Vec::with_capacity(term_stats.df as usize)),
                _ => None,
            };

            if doc_stats_map.is_none()
                && term_stats.df.saturating_mul(DOC_STATS_SCAN_RATIO) >= namespace_stats.doc_count
            {
                let doc_stats_started = profile_on.then(Instant::now);
                doc_stats_map = Some(Self::load_text_doc_stats_map(&engine, namespace)?);
                TextProfile::add(&mut profile.doc_stats, doc_stats_started);
            }

            let df = term_stats.df as f32;
            let idf = (1.0 + ((doc_count - df + 0.5) / (df + 0.5))).ln();
            let prefix = crate::text_index::posting_prefix(engine.tag_key(), namespace, token);
            let scan_started = profile_on.then(Instant::now);
            let postings_iter =
                engine.scan_partition_prefix_iter(BackendPartition::TextIndex, &prefix)?;
            TextProfile::add(&mut profile.postings_scan, scan_started);
            let loop_started = profile_on.then(Instant::now);
            for entry in postings_iter {
                let (posting_key, posting_value) = entry?;
                if crate::text_index::is_internal_key(&posting_key) {
                    continue;
                }
                let posting = crate::text_index::decode_posting(&posting_value).map_err(|err| {
                    Error::Search(ChainedError::msg(format!(
                        "text_query found an unreadable posting; run rebuild_index: {err}"
                    )))
                })?;
                let Some(record_tag) = crate::text_index::posting_record_tag(&prefix, &posting_key)
                else {
                    continue;
                };
                let doc_len = match &doc_stats_map {
                    Some(map) => Self::doc_len_from_map(map, posting.node_id, record_tag)?,
                    None => {
                        if let Some(stats) = doc_stats_cache.get(record_tag) {
                            stats.doc_len
                        } else {
                            let Some(stats) =
                                Self::load_text_doc_stats(&engine, namespace, record_tag)?
                            else {
                                return Err(Error::NotFound {
                                    kind: "document_stats".into(),
                                    id: "unknown".into(),
                                });
                            };
                            if stats.node_id != posting.node_id {
                                return Err(Error::Search(ChainedError::msg(
                                    "text_query found posting/doc stats mismatch; run rebuild_index",
                                )));
                            }
                            let doc_len = stats.doc_len;
                            doc_stats_cache.insert(record_tag.to_vec(), stats);
                            doc_len
                        }
                    }
                };

                let tf = posting.tf as f32;
                let doc_len = doc_len as f32;
                let denominator = tf
                    + crate::text_index::BM25_K1
                        * (1.0 - crate::text_index::BM25_B
                            + crate::text_index::BM25_B * (doc_len / avg_doc_len));
                let contribution = idf * ((tf * (crate::text_index::BM25_K1 + 1.0)) / denominator);
                scores
                    .entry(posting.node_id)
                    .and_modify(|score| *score += contribution)
                    .or_insert(contribution);
                if let Some(build) = cache_build.as_mut() {
                    build.push((posting.node_id, contribution));
                }
                if needs_positions {
                    candidate_positions
                        .entry(posting.node_id)
                        .or_default()
                        .insert(token.as_str(), posting.positions);
                }
                candidates_scored += 1;
            }
            TextProfile::add(&mut profile.postings_loop, loop_started);
            profile.postings = candidates_scored;

            if let (Some(build), Some(key), Some(generation)) = (cache_build, cache_key, generation)
            {
                engine
                    .cache
                    .store_scored_postings(key, generation, std::sync::Arc::new(build));
            }
        }

        // FIND-668: the ranking lives on `(node_id, score)` alone — phrase
        // membership is decided from the posting positions, which the scan
        // already holds. Only the candidates that can still enter the
        // `top_k` window get hydrated (see `select_ranked_candidates`).
        let ranked: Vec<(u128, f32)> = scores
            .into_iter()
            .filter(|(node_id, _)| {
                candidate_positions
                    .get(node_id)
                    .map(|positions| {
                        phrase::text_positions_match_phrases(positions, &query_plan.phrases)
                    })
                    .unwrap_or(query_plan.phrases.is_empty())
            })
            .collect();

        let hydrate_started = profile_on.then(Instant::now);
        // FIND-937: the query mask, built ONCE for the whole leg from the same
        // authority the vector leg uses for `InFilter` (`bitset_from_filters`).
        // It lets the hydration reject a candidate from the stored projection
        // before decoding its metadata payload.
        let query_mask = self.bitset_from_filters(namespace, filters)?.to_u128();
        let selected = select_ranked_candidates(
            ranked,
            top_k,
            |ids| {
                let started = hydration_probe::start(profile_on);
                // FIND-932: the window's filter is decided on the raw fields, so a
                // candidate that cannot enter the page is never materialized. Same
                // decision as the record filter (shared core, pinned by
                // `test_relational_gate_matches_record_filters`).
                let out = engine.get_many_where(ids, query_mask, |relational| {
                    let gate_started = hydration_probe::start(profile_on);
                    let passes = relational_passes_memory_gate(relational, namespace, filters);
                    hydration_probe::add(&hydration_probe::PROBE.filter_ns, gate_started);
                    passes
                });
                hydration_probe::add(&hydration_probe::PROBE.fetch_ns, started);
                out
            },
            |node| {
                let started = hydration_probe::start(profile_on);
                let kept = record_from_node(&node);
                hydration_probe::add(&hydration_probe::PROBE.record_ns, started);
                hydration_probe::bump(&hydration_probe::PROBE.records, kept.is_some() as u64);
                hydration_probe::bump(&hydration_probe::PROBE.kept, kept.is_some() as u64);
                kept
            },
        )?;
        TextProfile::add(&mut profile.hydrate, hydrate_started);

        let mut hits: Vec<MemorySearchHit> = selected
            .into_iter()
            .map(|(record, score)| MemorySearchHit {
                record,
                score,
                explanation: None,
            })
            .collect();

        hits.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.record.key.cmp(&b.record.key))
                .then(a.record.node_id.cmp(&b.record.node_id))
        });
        hits.truncate(top_k);

        // Feed search results into cache warmer co-access tracking
        if hits.len() >= 2 {
            let node_ids: Vec<u128> = hits.iter().map(|h| h.record.node_id).collect();
            engine.cache.warmer.record_co_access(&node_ids);
        }

        crate::metrics::record_text_lexical_query_measured(started.elapsed(), candidates_scored);
        if profile_on {
            profile.report(started);
        }
        Ok(hits)
    }
    /// Per-namespace doc-stats map (`record_tag → stats`) in a single prefix
    /// scan (FIND-668).
    ///
    /// The BM25 loop needs one `doc_len` per matching document. When the term
    /// matches a large share of the namespace, resolving them one point read
    /// at a time makes the query pay `df` storage round-trips; a single
    /// sequential scan of `internal\0doc\0<ns>\0*` reads every entry once and
    /// turns the loop's lookups into hash hits. Same values, same errors —
    /// only the access pattern changes.
    fn load_text_doc_stats_map(
        engine: &crate::storage::StorageEngine,
        namespace: &str,
    ) -> Result<HashMap<Vec<u8>, crate::text_index::TextDocStats>> {
        let prefix = crate::text_index::doc_stats_prefix(engine.tag_key(), namespace);
        let mut stats = HashMap::new();
        for entry in engine.scan_partition_prefix_iter(BackendPartition::TextIndex, &prefix)? {
            let (key, value) = entry?;
            let Some(tag) = key.strip_prefix(prefix.as_slice()) else {
                continue;
            };
            let decoded =
                crate::text_index::decode_doc_stats(&value).map_err(Error::serialization)?;
            stats.insert(tag.to_vec(), decoded);
        }
        Ok(stats)
    }

    /// Resolve one document's length from the preloaded map, preserving the two
    /// failures the point-read path reports (missing stats, posting/doc
    /// mismatch) instead of silently scoring the document differently.
    fn doc_len_from_map(
        map: &HashMap<Vec<u8>, crate::text_index::TextDocStats>,
        node_id: u128,
        record_tag: &[u8],
    ) -> Result<u32> {
        let Some(stats) = map.get(record_tag) else {
            return Err(Error::NotFound {
                kind: "document_stats".into(),
                id: "unknown".into(),
            });
        };
        if stats.node_id != node_id {
            return Err(Error::Search(ChainedError::msg(
                "text_query found posting/doc stats mismatch; run rebuild_index",
            )));
        }
        Ok(stats.doc_len)
    }

    /// Build a `FilterBitset` query mask from the given namespace and equality filters.
    ///
    /// Constructs a Bloom-like filter bitset in O(filters.len()) by projecting
    /// `("__ns__", namespace)` and each exact equality filter using
    /// [`metadata_hash_bit`](crate::sdk::serialization::metadata_hash_bit).
    pub(super) fn bitset_from_filters(
        &self,
        namespace: &str,
        filters: &MemoryMetadata,
    ) -> Result<FilterBitset> {
        let mut bitset = FilterBitset::new();
        bitset.set_bit(super::super::serialization::metadata_hash_bit(
            "__ns__", namespace,
        ));
        for (field, value) in filters {
            let repr = super::super::serialization::value_canonical_repr(value);
            bitset.set_bit(super::super::serialization::metadata_hash_bit(field, &repr));
        }
        Ok(bitset)
    }
}

/// Minimum number of candidates hydrated per batch.
///
/// A batch is the unit that reaches the store (`get_many`) and, through it,
/// the cache warmer's co-access table, which is **quadratic in the batch
/// length** (FIND-668: 10 000 text matches in one batch cost ~2 s). Keeping
/// batches bounded is what makes the cost per query independent of how many
/// documents the term matches.
const MIN_HYDRATE_BATCH: usize = 32;

/// How many batches worth of extra hydration a score tie may buy.
///
/// A tie that reaches the window boundary has to be hydrated whole, because
/// the caller orders equal scores by key (public order since the lexical leg
/// exists) and the winner is not knowable from `(node_id, score)` alone.
/// Wider ties keep the node-id order: deterministic, and the only cost a query
/// can pay is this ceiling.
const TIE_CEILING_BATCHES: usize = 8;

/// Preload the namespace doc-stats map when a term matches at least
/// `1 / DOC_STATS_SCAN_RATIO` of the namespace.
///
/// A sequential scan reads every entry once; the point-read path costs one
/// storage round-trip per matching document. The scan pays off once `df` is a
/// meaningful fraction of the corpus, which is exactly when the lexical leg
/// used to dominate a hybrid query (FIND-668: 10 000 of 10 000).
const DOC_STATS_SCAN_RATIO: u64 = 4;

/// Select the candidates that can still enter the caller's `top_k`, hydrating
/// them in bounded batches.
///
/// This is the retrieval contract for the lexical leg: BM25 ranks
/// `(doc_id, score)` pairs, and payload materialisation only ever happens for
/// the window that can still reach the final `top_k`. Hydrating every match
/// before ranking is what made `search_hybrid` scale with the corpus instead
/// of with `top_k` (FIND-668).
///
/// The walk is `(score desc, node_id asc)`; the caller re-sorts the survivors
/// with the public `(score, key, node_id)` order and truncates. So the window
/// is filled here and *widened* while an unhydrated candidate still ties with
/// the weakest kept score (that candidate's key could outrank a kept one),
/// bounded by `TIE_CEILING_BATCHES`.
///
/// `fetch` and `keep` are injected so the bounded-hydration invariant is
/// testable without a store.
pub(super) fn select_ranked_candidates<T>(
    mut ranked: Vec<(u128, f32)>,
    limit: usize,
    mut fetch: impl FnMut(&[u128]) -> Result<Vec<UnifiedNode>>,
    mut keep: impl FnMut(UnifiedNode) -> Option<T>,
) -> Result<Vec<(T, f32)>> {
    if limit == 0 || ranked.is_empty() {
        return Ok(Vec::new());
    }
    ranked.sort_unstable_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));

    let batch = limit.max(MIN_HYDRATE_BATCH);
    let ceiling = batch.saturating_mul(TIE_CEILING_BATCHES);
    let mut selected: Vec<(T, f32)> = Vec::with_capacity(limit.min(ranked.len()));
    let mut start = 0usize;
    while start < ranked.len() {
        let end = (start + batch).min(ranked.len());
        let ids: Vec<u128> = ranked[start..end].iter().map(|(id, _)| *id).collect();
        let mut nodes: HashMap<u128, UnifiedNode> = HashMap::with_capacity(ids.len());
        for node in fetch(&ids)? {
            nodes.insert(node.id, node);
        }
        for (node_id, score) in &ranked[start..end] {
            if let Some(node) = nodes.remove(node_id) {
                if let Some(value) = keep(node) {
                    selected.push((value, *score));
                }
            }
        }
        start = end;
        if selected.len() < limit {
            continue;
        }
        // Window filled: stop unless the next candidates tie with the weakest
        // kept score (their key could outrank a kept one) AND the whole tie
        // run fits in the ceiling — the run is counted from the ranking (no
        // store access), so an all-tied corpus costs nothing extra here.
        let cutoff = selected
            .iter()
            .map(|(_, score)| *score)
            .fold(f32::INFINITY, f32::min);
        let tie_run = ranked[start..]
            .iter()
            .take_while(|(_, score)| *score >= cutoff)
            .count();
        if tie_run == 0 || start.saturating_add(tie_run) > ceiling {
            break;
        }
    }
    Ok(selected)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_fetch(ids: &[u128]) -> Result<Vec<UnifiedNode>> {
        Ok(ids.iter().map(|id| UnifiedNode::new(*id)).collect())
    }

    /// Open a throwaway base and search it by text only.
    ///
    /// `FIND-668`: a scored posting list is a cache over the **corpus state**,
    /// not over the term, so two things have to hold — a warm list scores
    /// exactly like a cold one, and a write makes it stale. The generation bump
    /// in `write_backend_batch` is what ties the two.
    fn open_base() -> (tempfile::TempDir, Embedded) {
        let dir = tempfile::tempdir().expect("tempdir");
        let db = Embedded::open_with_config(crate::config::Config {
            storage_path: dir.path().join("db").to_string_lossy().to_string(),
            ..Default::default()
        })
        .expect("open db");
        (dir, db)
    }

    fn text_search(db: &Embedded, query: &str) -> Vec<(String, f32)> {
        let hits = db
            .search(MemorySearchRequest {
                namespace: "ns1".into(),
                text_query: Some(query.into()),
                top_k: 10,
                ..Default::default()
            })
            .expect("text search");
        hits.into_iter().map(|h| (h.record.key, h.score)).collect()
    }

    #[test]
    fn a_warm_scored_list_answers_exactly_like_the_cold_one() {
        let (_dir, db) = open_base();
        for i in 0..8 {
            db.put(MemoryInput::new(
                "ns1",
                format!("doc-{i}"),
                "alpha beta gamma",
            ))
            .expect("put");
        }
        db.put(MemoryInput::new("ns1", "doc-odd", "alpha beta alpha"))
            .expect("put");

        let cold = text_search(&db, "alpha beta");
        let warm = text_search(&db, "alpha beta");
        assert_eq!(cold.len(), 9);
        assert_eq!(
            cold, warm,
            "the cached list must carry the same scores, order included"
        );
    }

    #[test]
    fn a_posting_written_after_the_list_was_cached_is_found() {
        let (_dir, db) = open_base();
        db.put(MemoryInput::new("ns1", "doc-1", "alpha beta"))
            .expect("put");
        assert_eq!(text_search(&db, "alpha").len(), 1);
        // Warm the list, then add a document carrying the same term.
        assert_eq!(text_search(&db, "alpha").len(), 1);

        db.put(MemoryInput::new("ns1", "doc-2", "alpha gamma"))
            .expect("put");

        let keys: Vec<String> = text_search(&db, "alpha")
            .into_iter()
            .map(|(k, _)| k)
            .collect();
        assert_eq!(
            keys.len(),
            2,
            "a write must invalidate the list, not freeze the corpus: {keys:?}"
        );
    }

    #[test]
    fn a_deleted_document_disappears_from_the_cached_list() {
        let (_dir, db) = open_base();
        db.put(MemoryInput::new("ns1", "doc-1", "alpha beta"))
            .expect("put");
        db.put(MemoryInput::new("ns1", "doc-2", "alpha gamma"))
            .expect("put");
        assert_eq!(text_search(&db, "alpha").len(), 2);
        assert_eq!(text_search(&db, "alpha").len(), 2, "warm");

        db.delete("ns1", "doc-1").expect("delete");

        let keys: Vec<String> = text_search(&db, "alpha")
            .into_iter()
            .map(|(k, _)| k)
            .collect();
        assert_eq!(
            keys,
            vec!["doc-2".to_string()],
            "the deleted posting is gone"
        );
    }

    /// FIND-668: the hydration window is the ranking window, never the
    /// matching set. Distinct scores → no tie to resolve → one batch.
    #[test]
    fn hydration_batches_are_bounded_by_the_limit_not_the_matching_set() {
        let ranked: Vec<(u128, f32)> = (0..1_000u128)
            .map(|id| (id, 1.0 - id as f32 * 1e-6))
            .collect();
        let mut hydrated = 0usize;

        let selected = select_ranked_candidates(
            ranked,
            40,
            |ids| {
                hydrated += ids.len();
                fake_fetch(ids)
            },
            |node| Some(node.id),
        )
        .expect("selection");

        assert_eq!(selected.len(), 40, "the window is the requested limit");
        assert_eq!(
            hydrated, 40,
            "one batch of `limit` candidates — not the 1 000 matches"
        );
    }

    /// A score tie at the window boundary is hydrated whole, because the caller
    /// breaks ties by key: the winner is not knowable from `(node_id, score)`.
    #[test]
    fn boundary_score_tie_is_hydrated_whole() {
        let ranked: Vec<(u128, f32)> = (0..60u128).map(|id| (id, 1.0)).collect();
        let mut hydrated = 0usize;

        let selected = select_ranked_candidates(
            ranked,
            10,
            |ids| {
                hydrated += ids.len();
                fake_fetch(ids)
            },
            |node| Some(node.id),
        )
        .expect("selection");

        assert_eq!(
            hydrated, 60,
            "the whole tie group — every one of them could win on key"
        );
        assert_eq!(selected.len(), 60, "the caller sorts and truncates");
    }

    /// A tie wider than the ceiling stops there: the query's hydration stays
    /// the size of the window even when every candidate scores the same.
    #[test]
    fn a_tie_wider_than_the_ceiling_costs_only_the_window() {
        let ranked: Vec<(u128, f32)> = (0..5_000u128).map(|id| (id, 1.0)).collect();
        let mut hydrated = 0usize;

        let selected = select_ranked_candidates(
            ranked,
            40,
            |ids| {
                hydrated += ids.len();
                fake_fetch(ids)
            },
            |node| Some(node.id),
        )
        .expect("selection");

        assert_eq!(
            hydrated, 40,
            "the tie run is measured on the ranking — no hydration is spent on it"
        );
        assert_eq!(selected.len(), 40);
    }

    /// A candidate rejected by `keep` does not consume a slot: the walk keeps
    /// going until the window is filled with survivors (same page-filling rule
    /// the eager implementation had).
    #[test]
    fn rejected_candidates_do_not_shorten_the_page() {
        let ranked: Vec<(u128, f32)> = (0..100u128)
            .map(|id| (id, 1.0 - id as f32 * 1e-6))
            .collect();
        let selected = select_ranked_candidates(ranked, 5, fake_fetch, |node| {
            (node.id % 2 == 0).then_some(node.id)
        })
        .expect("selection");

        let best: Vec<u128> = selected.iter().take(5).map(|(id, _)| *id).collect();
        assert_eq!(best, vec![0, 2, 4, 6, 8], "five survivors, none rejected");
        assert!(selected.iter().all(|(id, _)| id % 2 == 0));
    }

    /// `FIND-1007`: a request that searched nothing is not a query.
    ///
    /// `top_k == 0` and a term-less query both used to record `(0, 0)` into the
    /// latency histogram — a sample indistinguishable from a real sub-millisecond
    /// query, so every percentile over `vanta_text_lexical_query_latency_ms` was
    /// dragged down by requests that never ran a search. They record nothing now.
    #[test]
    #[serial_test::serial(metrics)]
    fn a_no_op_request_records_no_latency_sample() {
        let (_dir, db) = open_base();
        db.put(MemoryInput::new("ns1", "doc-1", "alpha beta"))
            .expect("put");
        let filters = MemoryMetadata::default();
        let before = crate::metrics::operational_metrics_snapshot().text_lexical_queries;

        // Nothing to rank: no window.
        assert!(db
            .lexical_search("ns1", "alpha", &filters, 0)
            .expect("top_k 0")
            .is_empty());
        // Nothing to score: no terms.
        assert!(db
            .lexical_search("ns1", "", &filters, 10)
            .expect("term-less query")
            .is_empty());

        let after = crate::metrics::operational_metrics_snapshot().text_lexical_queries;
        assert_eq!(
            after, before,
            "a request that ran no search must publish no latency sample — `0 ms` is \
             indistinguishable from a measurement and lands in the percentile"
        );
    }

    /// `FIND-1007`: one real search publishes exactly one sample, and the sample
    /// carries the work it measured. The duration comes from `started`, never
    /// from a placeholder.
    #[test]
    #[serial_test::serial(metrics)]
    fn a_real_query_records_exactly_one_measured_sample() {
        let (_dir, db) = open_base();
        for i in 0..8 {
            db.put(MemoryInput::new(
                "ns1",
                format!("doc-{i}"),
                "alpha beta gamma",
            ))
            .expect("put");
        }
        let before = crate::metrics::operational_metrics_snapshot();

        let hits = text_search(&db, "alpha");

        let after = crate::metrics::operational_metrics_snapshot();
        assert!(!hits.is_empty(), "fixture must match: {hits:?}");
        assert_eq!(
            after.text_lexical_queries,
            before.text_lexical_queries + 1,
            "one search, one sample — no extra sample from a no-op path"
        );
        assert!(
            after.text_candidates_scored > before.text_candidates_scored,
            "the sample must carry the work it measured"
        );
    }

    /// `FIND-1007`: the histogram itself, not just the counter.
    ///
    /// A no-op observes **nothing**, and a real search observes **one** sample
    /// with a positive duration. `0` is reserved for "no measurement": the
    /// duration is observed as fractional milliseconds, so a real sub-millisecond
    /// query no longer floors to the same zero a literal did.
    #[test]
    #[cfg(feature = "prometheus")]
    #[serial_test::serial(metrics)]
    fn a_no_op_request_observes_no_latency_sample() {
        let (_dir, db) = open_base();
        for i in 0..8 {
            db.put(MemoryInput::new(
                "ns1",
                format!("doc-{i}"),
                "alpha beta gamma",
            ))
            .expect("put");
        }
        let hist = crate::metrics::TEXT_LEXICAL_QUERY_LATENCY_MS
            .as_ref()
            .expect("histogram must be registered under the prometheus feature");
        let filters = MemoryMetadata::default();
        let (samples, sum) = (hist.get_sample_count(), hist.get_sample_sum());

        db.lexical_search("ns1", "alpha", &filters, 0)
            .expect("top_k 0");
        db.lexical_search("ns1", "", &filters, 10)
            .expect("term-less query");
        assert_eq!(
            hist.get_sample_count(),
            samples,
            "a no-op must not observe a latency sample"
        );
        assert_eq!(
            hist.get_sample_sum(),
            sum,
            "nothing observed, nothing summed"
        );

        assert!(!text_search(&db, "alpha").is_empty());
        assert_eq!(
            hist.get_sample_count(),
            samples + 1,
            "one real search, one observed sample"
        );
        assert!(
            hist.get_sample_sum() > sum,
            "the observed duration must be positive: 0 ms is not a measurement"
        );
    }

    /// Ranking is by descending score, ties broken by node id — deterministic
    /// input, deterministic output.
    #[test]
    fn ranking_is_score_desc_then_node_id() {
        let ranked = vec![(7u128, 1.0), (3, 5.0), (9, 1.0), (1, 5.0)];
        let selected =
            select_ranked_candidates(ranked, 4, fake_fetch, |node| Some(node.id)).expect("ranking");

        let order: Vec<u128> = selected.iter().map(|(id, _)| *id).collect();
        assert_eq!(order, vec![1, 3, 7, 9]);
    }
}
