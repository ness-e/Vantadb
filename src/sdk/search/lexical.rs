use super::super::builder::Embedded;
use super::super::serialization::{matches_memory_filters, record_from_node};
use super::super::types::*;
use super::phrase;
use super::text_index;
use crate::backend::BackendPartition;
use crate::error::{ChainedError, Error, Result};
use crate::node::{FilterBitset, UnifiedNode};
use std::collections::BTreeMap;
use std::collections::HashMap;
use web_time::Instant;

impl Embedded {
    pub(super) fn lexical_search(
        &self,
        namespace: &str,
        query_text: &str,
        filters: &MemoryMetadata,
        top_k: usize,
    ) -> Result<Vec<MemorySearchHit>> {
        let started = Instant::now();
        let engine = self.engine_handle()?;
        text_index::ensure_text_index_query_ready(&engine)?;

        if top_k == 0 {
            crate::metrics::record_text_lexical_query(0, 0);
            return Ok(Vec::new());
        }

        let query_plan = crate::text_index::query_plan(query_text);
        if query_plan.terms.is_empty() {
            crate::metrics::record_text_lexical_query(0, 0);
            return Ok(Vec::new());
        }

        let Some(namespace_stats) = Self::load_text_namespace_stats(&engine, namespace)? else {
            crate::metrics::record_text_lexical_query(started.elapsed().as_millis() as u64, 0);
            return Ok(Vec::new());
        };
        if namespace_stats.doc_count == 0 {
            crate::metrics::record_text_lexical_query(started.elapsed().as_millis() as u64, 0);
            return Ok(Vec::new());
        }

        let doc_count = namespace_stats.doc_count as f32;
        let avg_doc_len = if namespace_stats.total_doc_len == 0 {
            1.0
        } else {
            namespace_stats.total_doc_len as f32 / doc_count
        };
        let mut scores: BTreeMap<u128, f32> = BTreeMap::new();
        // Positions are only needed to check phrase membership; a term-only
        // query never reads them, so 10 000 matching docs do not build 10 000
        // position maps for nothing.
        let needs_positions = !query_plan.phrases.is_empty();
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
            if doc_stats_map.is_none()
                && term_stats.df.saturating_mul(DOC_STATS_SCAN_RATIO) >= namespace_stats.doc_count
            {
                doc_stats_map = Some(Self::load_text_doc_stats_map(&engine, namespace)?);
            }

            let df = term_stats.df as f32;
            let idf = (1.0 + ((doc_count - df + 0.5) / (df + 0.5))).ln();
            let prefix = crate::text_index::posting_prefix(namespace, token);
            for entry in engine.scan_partition_prefix_iter(BackendPartition::TextIndex, &prefix)? {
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
                if needs_positions {
                    candidate_positions
                        .entry(posting.node_id)
                        .or_default()
                        .insert(token.as_str(), posting.positions);
                }
                candidates_scored += 1;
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

        let selected = select_ranked_candidates(
            ranked,
            top_k,
            |ids| engine.get_many(ids),
            |node| {
                record_from_node(&node).filter(|record| {
                    record.namespace == namespace && matches_memory_filters(record, filters)
                })
            },
        )?;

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

        crate::metrics::record_text_lexical_query(
            started.elapsed().as_millis() as u64,
            candidates_scored,
        );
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
        let prefix = crate::text_index::doc_stats_prefix(namespace);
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
