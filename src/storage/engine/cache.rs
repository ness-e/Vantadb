//! Cache layer: hot-node volatile cache, BM25 text caches, cardinality stats, warmer.
//!
//! [`CacheLayer`] owns the five pure-cache fields extracted from
//! `StorageEngine` (C2S3b, SRP): volatile LRU-ish map, the two BM25
//! caches, the cardinality map and the predictive
//! [`CacheWarmer`](crate::cache_warmer::CacheWarmer). `FIND-668` adds a sixth:
//! the scored posting lists behind a generation stamp.
//! No I/O, no WAL, no backend access — unit-testable without storage.
//! Delegation is 1:1, same lock discipline the engine used inline
//! (`try_write` fast path with `read` fallback on contention, ERR-036).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use parking_lot::RwLock;
use web_time::{SystemTime, UNIX_EPOCH};

use crate::node::UnifiedNode;

/// Pure cache state: volatile map + text caches + cardinality + warmer.
///
/// All methods are thin state operations with the same lock discipline the
/// engine used inline. Sealed `pub(crate)` (precedente C2S1/S3-txn, C-SEALED).
pub(crate) struct CacheLayer {
    /// Volatile LRU cache for hot (frequently accessed) nodes.
    pub(crate) volatile: RwLock<HashMap<u128, UnifiedNode>>,
    /// Counts write-path invalidations of [`Self::volatile`] (`FIND-222`).
    ///
    /// `prefetch_related` materializes a node, drops every lock, and only then
    /// inserts it — and the write path's own `remove` is what makes that insert
    /// land on a `Vacant` entry. The prefetch snapshots this counter before
    /// materializing and re-reads it under the cache write lock: a bump in
    /// between means a writer invalidated the cache after the node was read, so
    /// the insert is skipped. Precision is deliberately coarse (one global
    /// counter, not a per-node epoch): a skipped prefetch costs a cache miss and
    /// never correctness. `ponytail: global counter — per-node epochs only if a
    /// benchmark shows the false-negative rate hurts`.
    invalidation_generation: AtomicU64,
    /// In-memory cache for BM25 term stats to avoid redundant I/O during ingestion.
    pub(crate) text_stats: RwLock<HashMap<(String, String), crate::text_index::TextTermStats>>,
    /// In-memory cache for BM25 namespace stats.
    pub(crate) text_ns: RwLock<HashMap<String, crate::text_index::TextNamespaceStats>>,
    /// Text-index generation (`FIND-668`): bumped by every committed
    /// `TextIndex` write. A cached posting list stamped with an older value is
    /// stale and is ignored on sight.
    ///
    /// The stamp is intentionally global rather than per term: a namespace
    /// write invalidates every cached list, which costs a rebuild and can never
    /// answer from a corpus state that no longer exists.
    pub(crate) text_generation: AtomicU64,
    /// Already-scored posting lists, per `(namespace, token tag hex)`.
    pub(crate) text_postings: RwLock<TextPostingsCache>,
    /// Lightweight cardinality statistics for query optimization.
    pub(crate) cardinality_stats: RwLock<HashMap<String, HashMap<String, usize>>>,
    /// Predictive cache warmer for co-access tracking and prefetch (OLD-20).
    pub(crate) warmer: crate::cache_warmer::CacheWarmer,
}

/// Evict the field with the fewest distinct values once `stats` holds more than
/// `MAX_CARDINALITY_PAIRS` pairs — the single authority for that policy
/// (FIND-915; call sites: insert, the two delete paths and the startup rebuild).
///
/// The tie-break is the FIELD NAME, never the map's iteration order. The old
/// `min_by_key(|(_, m)| m.len())` left the survivor set to `HashMap` iteration
/// order, which `RandomState` re-seeds per process: two runs over the same data
/// could keep different fields, and a test that asserts which field falls passed
/// three runs and failed the fourth in the same binary. Ordering by
/// `(len, name)` makes the result a function of the data alone.
pub(crate) fn cap_cardinality_pairs(stats: &mut HashMap<String, HashMap<String, usize>>) {
    let total: usize = stats.values().map(|m| m.len()).sum();
    if total <= crate::config::MAX_CARDINALITY_PAIRS {
        return;
    }
    let victim = stats
        .iter()
        .min_by(|a, b| a.1.len().cmp(&b.1.len()).then(a.0.cmp(b.0)))
        .map(|(field, _)| field.clone());
    if let Some(field) = victim {
        stats.remove(&field);
    }
}

impl CacheLayer {
    /// Build an empty layer around a pre-built cardinality map.
    ///
    /// The map is built by `StorageEngine::initialize_cardinality_stats`
    /// (needs the backend), so the caller passes it in — the manager
    /// itself performs no I/O (Spec decisión 7).
    pub(crate) fn new(cardinality_stats: HashMap<String, HashMap<String, usize>>) -> Self {
        Self {
            volatile: RwLock::new(HashMap::new()),
            invalidation_generation: AtomicU64::new(0),
            text_stats: RwLock::new(HashMap::new()),
            text_ns: RwLock::new(HashMap::new()),
            text_generation: AtomicU64::new(0),
            text_postings: RwLock::new(TextPostingsCache::default()),
            cardinality_stats: RwLock::new(cardinality_stats),
            warmer: crate::cache_warmer::CacheWarmer::new(),
        }
    }

    /// Volatile-cache probe (ERR-036: never block the read hot path).
    /// `None` = miss; `Some(Some)` = hit; `Some(None)` = tombstoned hit.
    ///
    /// Moved 1:1 from `StorageEngine::lookup_volatile` (get.rs):
    /// same `try_write` fast path with `read` fallback, same
    /// hits/last_accessed bookkeeping on the write path only.
    pub(crate) fn lookup_volatile(&self, id: u128) -> Option<Option<UnifiedNode>> {
        match self.volatile.try_write() {
            Some(mut guard) => match guard.get_mut(&id) {
                Some(n) if n.flags.is_set(crate::node::NodeFlags::TOMBSTONE) => Some(None),
                Some(n) => {
                    n.hits += 1;
                    n.last_accessed = now_ms_epoch_millis();
                    Some(Some(n.clone()))
                }
                None => None,
            },
            None => match self.volatile.read().get(&id) {
                Some(n) if n.flags.is_set(crate::node::NodeFlags::TOMBSTONE) => Some(None),
                Some(n) => Some(Some(n.clone())),
                None => None,
            },
        }
    }

    /// Current invalidation generation (`FIND-222`). Sampled by the prefetch
    /// **before** it materializes a warm node and re-read under the cache write
    /// lock before inserting it.
    pub(crate) fn invalidation_generation(&self) -> u64 {
        self.invalidation_generation.load(Ordering::SeqCst)
    }

    /// Record that the cache is about to lose (or did lose) an entry the write
    /// path just changed. Callers that already hold the `volatile` write guard
    /// call this immediately before their `remove`, so the bump and the removal
    /// are one critical section for any concurrent prefetch.
    pub(crate) fn note_invalidation(&self) {
        self.invalidation_generation.fetch_add(1, Ordering::SeqCst);
    }

    /// Bump + remove in one critical section: the invalidation must be the
    /// **last** step of the writer, after the durable mutation that makes the
    /// old payload unreadable (`FIND-222`).
    pub(crate) fn invalidate(&self, id: u128) {
        let mut guard = self.volatile.write();
        self.note_invalidation();
        guard.remove(&id);
    }

    /// Read-through fill (`FIND-936`): stash the nodes the read path just
    /// materialized, so the next query that asks for them skips the backend
    /// batch, the payload decode and the vector decode.
    ///
    /// **Why the read path and not the write path.** The write path already
    /// fills this map — but only for `NodeTier::Hot` nodes (`cache_batch_hot_nodes`),
    /// and a Cold write *removes* its entry. A freshly inserted record is Cold,
    /// so in a read-mostly workload nothing is ever in the map: the lexical leg
    /// measured `cache_hits=0` on every query (`FIND-932`'s probe). Filling from
    /// the write path would mean caching every Cold node too, which turns the
    /// volatile map into a second copy of the store.
    ///
    /// **Invalidation.** The key stays the bare `u128` id; the namespace
    /// generation is *not* part of it. Every writer already ends by either
    /// overwriting the entry (Hot) or `invalidate`-ing it — bump + `remove` in
    /// one critical section — so a stale entry cannot outlive a write. What this
    /// fill adds is the race the prefetch already had to solve (`FIND-222`):
    /// `generation` is sampled **before** the caller materializes, and a bump
    /// observed here means a writer landed in between, so the whole fill is
    /// dropped. Combined with `or_insert` (never overwrite an entry that may be
    /// newer than what was read), the fill can only ever add a node that is
    /// still exactly what the caller just read.
    ///
    /// **Cost.** One `try_write` — never blocking (ERR-036): a contended lock
    /// drops the fill, which costs the *next* query a miss and never
    /// correctness. A node already present costs a hash probe, not a clone.
    pub(crate) fn fill_materialized(&self, generation: u64, nodes: &[UnifiedNode]) {
        if nodes.is_empty() {
            return;
        }
        let Some(mut guard) = self.volatile.try_write() else {
            return;
        };
        if self.invalidation_generation() != generation {
            return;
        }
        // Same ceiling `cache_batch_hot_nodes` enforces (~RAM/4 at 1536 B a
        // node). Checked here too so a large scan cannot grow the map past it
        // from the read side; past the ceiling the fill stops rather than
        // triggering eviction, which belongs to the write path (it holds
        // `insert_lock`).
        let max_nodes =
            (crate::hardware::HardwareCapabilities::global().total_memory / 4 / 1536) as usize;
        for node in nodes {
            if guard.len() >= max_nodes {
                return;
            }
            // A tombstoned node is already answered from the map as "gone"; it
            // is never materialized by the caller, but the guard is cheap.
            if node.flags.is_set(crate::node::NodeFlags::TOMBSTONE) {
                continue;
            }
            let vacant = !guard.contains_key(&node.id);
            if vacant {
                guard.insert(node.id, node.clone());
            }
        }
    }

    // ── Scored posting lists (FIND-668) ───────────────────────────────────

    /// Generation a cached posting list must match to be usable.
    pub(crate) fn text_index_generation(&self) -> u64 {
        self.text_generation.load(Ordering::SeqCst)
    }

    /// Declare every cached posting list stale. Callers bump **after** the
    /// `TextIndex` write committed, so a list can only be built from a corpus
    /// state that includes that write.
    ///
    /// Counted (`FIND-121`): this bump is the write that costs the read path
    /// every list, which is the ceiling the cache declared and nobody measured.
    pub(crate) fn bump_text_index_generation(&self) {
        self.text_generation.fetch_add(1, Ordering::SeqCst);
        crate::metrics::record_text_postings_cache_invalidation();
    }

    /// The scored list for one term, or `None` when absent or stale.
    ///
    /// Every probe is counted (`FIND-121`): a stale list and an absent one are
    /// both misses, because both cost the query a rebuild.
    pub(crate) fn cached_scored_postings(
        &self,
        key: &(String, String),
    ) -> Option<Arc<Vec<(u128, f32)>>> {
        let guard = self.text_postings.read();
        let fresh = guard
            .lists
            .get(key)
            .filter(|(stamp, _)| *stamp == self.text_index_generation())
            .map(|(_, list)| Arc::clone(list));
        crate::metrics::record_text_postings_cache_probe(fresh.is_some());
        fresh
    }

    /// Whether a term with this many matching documents is worth caching.
    ///
    /// One list longer than [`MAX_CACHEABLE_POSTING_LIST`] would evict every
    /// other list and is better paid per query.
    pub(crate) fn caches_scored_postings(&self, df: u64) -> bool {
        df <= MAX_CACHEABLE_POSTING_LIST as u64
    }

    /// Cache one term's scored postings, stamped with `generation`.
    ///
    /// A list longer than [`MAX_CACHEABLE_POSTING_LIST`] is not cached: one
    /// such term would evict the whole cache and is better paid per query.
    pub(crate) fn store_scored_postings(
        &self,
        key: (String, String),
        generation: u64,
        list: Arc<Vec<(u128, f32)>>,
    ) {
        let mut guard = self.text_postings.write();
        guard.store(key, generation, list);
    }
}

/// Ceiling on the postings held across every cached term list.
///
/// One entry is 32 B (`u128` + `f32` with the `u128` alignment), so the ceiling
/// is the whole memory knob: 2 M postings ≈ 64 MB worst case. Past it the cache
/// drops half of its lists — same watermark policy as the stats caches, and the
/// only cost of an eviction is a rebuild.
pub(crate) const MAX_CACHED_POSTINGS: usize = 2_000_000;

/// A single term matching more documents than this is scored on every query
/// instead of being cached: one such list would evict every other list.
pub(crate) const MAX_CACHEABLE_POSTING_LIST: usize = 250_000;

/// Already-scored posting lists, keyed by `(namespace, token tag hex)`.
///
/// BM25's contribution for one posting is fixed for a given corpus state —
/// `idf` and `avg_doc_len` are namespace-level, `tf` and `doc_len` per document
/// — so the list can be stored already scored. A repeated term then costs one
/// hash probe plus a linear walk instead of a `range` scan of `Σdf` entries,
/// a decode per entry, and a doc-stats pass (measured: 9.8 ms + 6.5 ms + 6.5 ms
/// of a 23 ms lexical leg at 10 000 documents, `FIND-668`).
///
/// Staleness is handled by the stamp, never by the key: any `TextIndex` write
/// bumps the engine's generation and every list built before it stops matching.
/// A stale list is ignored on sight and reclaimed by the watermark, so a write
/// costs correctness nothing and memory only until the next eviction.
#[derive(Default)]
pub(crate) struct TextPostingsCache {
    /// `(generation, scored list)` per term.
    lists: HashMap<(String, String), (u64, Arc<Vec<(u128, f32)>>)>,
    /// Postings currently held (sum of the cached list lengths).
    held: usize,
}

impl TextPostingsCache {
    fn store(&mut self, key: (String, String), generation: u64, list: Arc<Vec<(u128, f32)>>) {
        if list.len() > MAX_CACHEABLE_POSTING_LIST {
            return;
        }
        let len = list.len();
        if let Some((_, replaced)) = self.lists.insert(key, (generation, list)) {
            self.held = self.held.saturating_sub(replaced.len());
        }
        self.held += len;
        if self.held > MAX_CACHED_POSTINGS {
            // ponytail: watermark eviction — drop half the lists, arbitrary
            // order. Picking victims by recency or hit rate is a policy the
            // numbers do not ask for yet; a miss only costs a rebuild.
            let surplus: Vec<(String, String)> = self
                .lists
                .keys()
                .take(self.lists.len() / 2)
                .cloned()
                .collect();
            for victim in surplus {
                if let Some((_, dropped)) = self.lists.remove(&victim) {
                    self.held = self.held.saturating_sub(dropped.len());
                }
            }
        }
    }
}

/// Millis since epoch (single clock read for access bookkeeping).
///
/// Private duplicate of `get.rs::now_ms_epoch_millis` to keep this module
/// dependency-free (no sibling imports; manager puro estado).
fn now_ms_epoch_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_node(id: u128) -> UnifiedNode {
        let mut node = UnifiedNode::new(id);
        node.vector = crate::node::VectorRepresentations::Full(vec![0.1, 0.2, 0.3]);
        node
    }

    #[test]
    fn cache_layer_new_starts_empty() {
        let layer = CacheLayer::new(HashMap::new());
        assert!(layer.volatile.read().is_empty());
        assert!(layer.text_stats.read().is_empty());
        assert!(layer.text_ns.read().is_empty());
        assert!(layer.cardinality_stats.read().is_empty());
        assert!(layer.lookup_volatile(1).is_none());
    }

    #[test]
    fn cache_layer_new_keeps_cardinality_map() {
        let mut stats = HashMap::new();
        stats.insert("f".to_string(), HashMap::from([("v".to_string(), 2)]));
        let layer = CacheLayer::new(stats);
        assert_eq!(
            layer.cardinality_stats.read().get("f").unwrap().get("v"),
            Some(&2)
        );
    }

    #[test]
    fn cache_layer_lookup_hit_and_miss() {
        let layer = CacheLayer::new(HashMap::new());
        assert!(layer.lookup_volatile(7).is_none());
        layer.volatile.write().insert(7, sample_node(7));
        assert!(matches!(layer.lookup_volatile(7), Some(Some(ref n)) if n.id == 7));
    }

    /// `FIND-936`: the read path fills the map, so the entry a reader just
    /// built is what the next reader gets.
    #[test]
    fn fill_materialized_serves_the_next_reader() {
        let layer = CacheLayer::new(HashMap::new());
        let generation = layer.invalidation_generation();
        assert!(layer.lookup_volatile(11).is_none(), "cold");

        layer.fill_materialized(generation, &[sample_node(11)]);
        match layer.lookup_volatile(11) {
            Some(Some(node)) => assert_eq!(node.id, 11),
            _ => panic!("the fill must make the node readable without a backend trip"),
        }
    }

    /// `FIND-936`: a writer that invalidated between the caller sampling the
    /// generation and the fill landing means the node the caller built may
    /// already be stale, so the whole fill is dropped. This is the `FIND-222`
    /// fence, and dropping a fill only costs the next reader a miss.
    #[test]
    fn fill_materialized_is_dropped_when_a_writer_invalidated() {
        let layer = CacheLayer::new(HashMap::new());
        let sampled = layer.invalidation_generation();
        layer.note_invalidation(); // a writer landed after the sample
        layer.fill_materialized(sampled, &[sample_node(12)]);
        assert!(
            layer.lookup_volatile(12).is_none(),
            "a fill carrying a generation the writer has already moved past must not land"
        );
    }

    /// `FIND-936`: the fill never overwrites an entry — the one in the map may
    /// be newer than what the caller materialized.
    #[test]
    fn fill_materialized_never_overwrites_an_existing_entry() {
        let layer = CacheLayer::new(HashMap::new());
        let mut fresh = sample_node(13);
        fresh.vector = crate::node::VectorRepresentations::Full(vec![9.0, 9.0, 9.0]);
        layer.volatile.write().insert(13, fresh);

        let generation = layer.invalidation_generation();
        layer.fill_materialized(generation, &[sample_node(13)]); // older payload

        match layer.lookup_volatile(13) {
            Some(Some(node)) => assert_eq!(
                node.vector,
                crate::node::VectorRepresentations::Full(vec![9.0, 9.0, 9.0]),
                "the entry already in the map must survive the fill"
            ),
            _ => panic!("the existing entry must still be there"),
        }
    }

    /// `FIND-936`: `FIND-222`'s invariant, now that the **read** path also
    /// inserts. A write ends by removing the entry, and a removal does not care
    /// who filled it — so a filled entry cannot survive the write that makes it
    /// stale. This is why the key does not need the namespace generation in it.
    #[test]
    fn a_write_invalidates_what_the_read_path_filled() {
        let layer = CacheLayer::new(HashMap::new());
        let generation = layer.invalidation_generation();
        layer.fill_materialized(generation, &[sample_node(14)]);
        assert!(layer.lookup_volatile(14).is_some(), "filled and readable");

        layer.invalidate(14); // the write path's last step
        assert!(
            layer.lookup_volatile(14).is_none(),
            "the write must take the reader-filled entry with it"
        );
    }

    /// A tombstoned node is never materialized, and the fill must not smuggle
    /// one in that the read path would then answer as "gone but present".
    #[test]
    fn fill_materialized_skips_tombstones() {
        let layer = CacheLayer::new(HashMap::new());
        let generation = layer.invalidation_generation();
        let mut node = sample_node(15);
        node.flags.set(crate::node::NodeFlags::TOMBSTONE);
        layer.fill_materialized(generation, &[node]);
        assert!(layer.volatile.read().get(&15).is_none());
    }

    #[test]
    fn cache_layer_lookup_tombstone_maps_to_none() {
        let layer = CacheLayer::new(HashMap::new());
        let mut node = sample_node(9);
        node.flags.set(crate::node::NodeFlags::TOMBSTONE);
        layer.volatile.write().insert(9, node);
        assert!(matches!(layer.lookup_volatile(9), Some(None)));
    }

    /// `FIND-121`: the scored-postings cache declares a ceiling — "a write
    /// invalidates every list, so an interleaved write+read workload barely
    /// hits" — that nobody measured. This workload measures it: read-write-read
    /// over three terms, then one namespace write, then read again.
    ///
    /// Expected arithmetic on 9 probes: 3 misses (cold) + 3 hits (warm) + 3
    /// misses (stale after the bump) → hit-rate 3/9 = 0.333, 1 invalidation.
    #[test]
    fn postings_cache_hit_rate_under_write_read_interleaving() {
        let layer = CacheLayer::new(HashMap::new());
        let keys: Vec<(String, String)> = ["alpha", "beta", "gamma"]
            .iter()
            .map(|t| ("ns".to_string(), (*t).to_string()))
            .collect();

        let read = |layer: &CacheLayer, key: &(String, String)| {
            if let Some(list) = layer.cached_scored_postings(key) {
                assert_eq!(list.len(), 1);
            }
        };

        let cold = crate::metrics::operational_metrics_snapshot();
        // Cold: every probe is a miss.
        for key in &keys {
            read(&layer, key);
        }
        // Warm: the search path caches what it built, then re-probes.
        let generation = layer.text_index_generation();
        for key in &keys {
            layer.store_scored_postings(key.clone(), generation, Arc::new(vec![(1u128, 0.5f32)]));
            read(&layer, key);
        }
        // One namespace write: the stamp moves, every list goes stale.
        layer.bump_text_index_generation();
        for key in &keys {
            read(&layer, key);
        }

        let after = crate::metrics::operational_metrics_snapshot();
        let hits = after.text_postings_cache_hits - cold.text_postings_cache_hits;
        let misses = after.text_postings_cache_misses - cold.text_postings_cache_misses;
        let invalidations =
            after.text_postings_cache_invalidations - cold.text_postings_cache_invalidations;

        assert_eq!(hits, 3, "three warm probes hit");
        assert_eq!(misses, 6, "three cold probes + three stale probes miss");
        assert_eq!(invalidations, 1, "one write, one generation bump");
        let hit_rate = hits as f64 / (hits + misses) as f64;
        assert!(
            (hit_rate - 1.0 / 3.0).abs() < 1e-9,
            "interleaved write+read hit-rate is 1/3, got {hit_rate}"
        );
    }
}
