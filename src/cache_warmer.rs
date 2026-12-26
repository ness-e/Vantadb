//! Predictive cache warming — co-access tracking and HNSW top-layer prefetch.
//!
//! Tracks which node IDs are frequently accessed together so that when one
//! is fetched, its co-accessed partners are proactively loaded into the
//! volatile cache (prefetch). Also provides HNSW top-layer node discovery
//! for warming the graph entry point and its top-layer neighbors.
//!
//! # Co-access table
//!
//! `co_access[A][B]` = how many times B has been observed in the same access
//! batch as A (via `record_co_access`). When `get(A)` triggers a cache miss,
//! `suggest_warm_ids(A)` returns the B's whose count >= `min_accesses`,
//! sorted by descending frequency.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

use parking_lot::RwLock;

/// Upper bound on distinct (A,B) co-access pairs retained by the warmer
/// (~64-90 bytes/pair in the nested HashMap). Prevents the O(n²) pair table
/// from exhausting the heap under long, high-cardinality workloads.
///
/// AUDIT-04: the 10K/128d/1000q hybrid benchmark grew `co_access` at
/// ~2 MB/query (each `get_many` records every candidate pair), reaching
/// ~2.5 GB and aborting the process with 0xC0000409 ("memory allocation of
/// 270352 bytes failed") once the heap was exhausted. Once the table hits
/// this cap it stops learning NEW pairs (existing pairs keep updating), so
/// prefetch behavior for already-tracked hot pairs is preserved. Decay lifts
/// the cap once the surviving table fits under it again (REVIEW-09).
pub const MAX_CO_ACCESS_PAIRS: usize = 1_000_000;

/// Tracks co-access patterns and predicts which nodes to prefetch.
pub(crate) struct CacheWarmer {
    /// `co_access[A][B]` = number of times B was accessed together with A.
    co_access: RwLock<HashMap<u128, HashMap<u128, u32>>>,
    /// Minimum co-access count before prefetch is triggered.
    min_accesses: u32,
    /// Maximum number of nodes to prefetch in a single trigger.
    max_prefetch: usize,
    /// Maximum number of distinct pairs before new-pair learning stops.
    max_pairs: usize,
    /// Total number of co-access recording events.
    total_events: AtomicU64,
    /// Warm ids handed to the read path by `suggest_warm_ids` — the denominator
    /// of `prefetch_hits` (`FIND-939`).
    prefetch_attempts: AtomicU64,
    /// Warm ids the read path materialized and inserted into the volatile cache.
    prefetch_hits: AtomicU64,
    /// Number of distinct (A,B) pairs currently in the table.
    pair_count: AtomicUsize,
    /// Set once `pair_count` reaches `max_pairs`; new pairs are no longer
    /// learned until decay shrinks the table under `max_pairs` again,
    /// which lifts the latch (REVIEW-09).
    saturated: AtomicBool,
}

/// Bundle of cache warmer metrics, read all at once.
///
/// `FIND-939`: the production surface is `OperationalMetricsSnapshot`
/// (`cache_warmer_prefetch_hits` / `cache_warmer_prefetch_attempts`), fed at the
/// event itself. This bundle is only for tests that want the five numbers
/// together, so it is `cfg(test)` — not `#[allow(dead_code)]` papering over a
/// function nothing calls.
#[cfg(test)]
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct CacheWarmerMetrics {
    /// Number of distinct nodes in the co-access table.
    pub tracked_nodes: usize,
    /// Total number of co-access pairs across all tracked nodes.
    pub total_pairs: usize,
    /// Total co-access recording events.
    pub total_events: u64,
    /// Warm ids handed to the read path (the denominator of `prefetch_hits`).
    pub prefetch_attempts: u64,
    /// Number of successful prefetch predictions (prefetch → subsequent access).
    pub prefetch_hits: u64,
}

impl CacheWarmer {
    /// Create a new cache warmer with default thresholds.
    pub fn new() -> Self {
        Self {
            co_access: RwLock::new(HashMap::new()),
            min_accesses: 3,
            max_prefetch: 8,
            max_pairs: MAX_CO_ACCESS_PAIRS,
            total_events: AtomicU64::new(0),
            prefetch_attempts: AtomicU64::new(0),
            prefetch_hits: AtomicU64::new(0),
            pair_count: AtomicUsize::new(0),
            saturated: AtomicBool::new(false),
        }
    }

    /// Create a cache warmer with explicit thresholds.
    ///
    /// * `min_accesses` — minimum co-access frequency before suggesting a prefetch.
    /// * `max_prefetch` — maximum nodes to prefetch per trigger.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn with_config(min_accesses: u32, max_prefetch: usize) -> Self {
        Self {
            co_access: RwLock::new(HashMap::new()),
            min_accesses,
            max_prefetch,
            max_pairs: MAX_CO_ACCESS_PAIRS,
            total_events: AtomicU64::new(0),
            prefetch_attempts: AtomicU64::new(0),
            prefetch_hits: AtomicU64::new(0),
            pair_count: AtomicUsize::new(0),
            saturated: AtomicBool::new(false),
        }
    }

    /// Create a cache warmer with explicit thresholds and a pair-table cap.
    ///
    /// Exposed for tests so the saturation path can be exercised cheaply;
    /// production callers use `with_config` (which applies `MAX_CO_ACCESS_PAIRS`).
    #[cfg_attr(not(test), allow(dead_code))]
    fn with_config_and_cap(min_accesses: u32, max_prefetch: usize, max_pairs: usize) -> Self {
        Self {
            co_access: RwLock::new(HashMap::new()),
            min_accesses,
            max_prefetch,
            max_pairs,
            total_events: AtomicU64::new(0),
            prefetch_attempts: AtomicU64::new(0),
            prefetch_hits: AtomicU64::new(0),
            pair_count: AtomicUsize::new(0),
            saturated: AtomicBool::new(false),
        }
    }

    /// Record that a set of IDs was accessed together.
    ///
    /// Typically called after `get_many()` or when search results are returned.
    /// For each pair (A, B) in the slice, increments the co-access count.
    /// Auto-decays old patterns every 1000 events to prevent stale data buildup.
    ///
    /// Memory bound: once `max_pairs` distinct pairs are tracked, NEW pairs are
    /// no longer inserted — only already-tracked pairs get their count bumped.
    /// Without this cap the table grows O(n²) with distinct node pairs (AUDIT-04).
    /// Periodic decay shrinks the table; once it fits back under the cap the
    /// saturation latch is lifted and learning of new pairs resumes (REVIEW-09).
    pub fn record_co_access(&self, ids: &[u128]) {
        if ids.len() < 2 {
            return;
        }
        let prev = self.total_events.fetch_add(1, Ordering::Relaxed);
        // Auto-decay every 1000 events — halves all counts to age out stale patterns
        if prev > 0 && prev % 1000 == 0 {
            self.decay();
        }
        let mut table = self.co_access.write();
        if self.saturated.load(Ordering::Relaxed) {
            // Table at cap: refresh existing pairs only, do not learn new ones.
            for (i, &a) in ids.iter().enumerate() {
                if let Some(entry) = table.get_mut(&a) {
                    for &b in &ids[i + 1..] {
                        if let Some(count) = entry.get_mut(&b) {
                            *count = count.saturating_add(1);
                        }
                    }
                }
            }
            return;
        }
        // NOTE (FIND-1168): recording all n(n-1)/2 unordered pairs is
        // inherently Ω(n²) in time and space (enforced by
        // `find935_record_co_access_cost_by_batch_size` and bounded by
        // `MAX_CO_ACCESS_PAIRS`; `FIND-935` already removed this from
        // `get_many_where`). Use a single `Entry` lookup per pair instead of
        // the previous `contains_key` + `entry().or_insert(0)` + `get()`.
        let mut new_pairs = 0usize;
        for (i, &a) in ids.iter().enumerate() {
            let entry = table.entry(a).or_default();
            for &b in &ids[i + 1..] {
                match entry.entry(b) {
                    std::collections::hash_map::Entry::Occupied(mut e) => {
                        let count = e.get_mut();
                        *count = count.saturating_add(1);
                    }
                    std::collections::hash_map::Entry::Vacant(e) => {
                        e.insert(1);
                        new_pairs += 1;
                    }
                }
            }
        }
        if new_pairs > 0 {
            let total = self.pair_count.fetch_add(new_pairs, Ordering::Relaxed) + new_pairs;
            if total >= self.max_pairs {
                self.saturated.store(true, Ordering::Relaxed);
            }
        }
    }

    /// Return node IDs to prefetch for a given just-accessed node.
    ///
    /// `cache_contains` is called for each candidate to avoid re-fetching
    /// nodes already in the volatile cache. Only IDs whose co-access count
    /// >= `min_accesses` are returned.
    ///
    /// `FIND-939`: every id handed out here is one materialization the read
    /// path is about to pay for, so it is counted as a prefetch *attempt*.
    /// That is the denominator `prefetch_hits` needs: a hit count alone cannot
    /// say whether the warmer pays, only how often it landed.
    pub fn suggest_warm_ids(&self, id: u128, cache_contains: impl Fn(u128) -> bool) -> Vec<u128> {
        let table = self.co_access.read();
        let Some(related) = table.get(&id) else {
            return Vec::new();
        };

        // Collect candidates above threshold
        let mut candidates: Vec<(u128, u32)> = related
            .iter()
            .filter(|(_, &count)| count >= self.min_accesses)
            .map(|(&id, &count)| (id, count))
            .collect();

        if candidates.is_empty() {
            return Vec::new();
        }

        // Sort by co-access count descending, take top N
        candidates.sort_unstable_by_key(|b| std::cmp::Reverse(b.1));
        let handed_out: Vec<u128> = candidates
            .into_iter()
            .take(self.max_prefetch)
            .filter(|(id, _)| !cache_contains(*id))
            .map(|(id, _)| id)
            .collect();
        if !handed_out.is_empty() {
            let n = handed_out.len() as u64;
            self.prefetch_attempts.fetch_add(n, Ordering::Relaxed);
            crate::metrics::record_cache_warmer_prefetch_attempts(n);
        }
        handed_out
    }

    /// Record that a prefetched node was subsequently accessed (a hit).
    pub fn record_prefetch_hit(&self) {
        self.prefetch_hits.fetch_add(1, Ordering::Relaxed);
        // FIND-939: the snapshot counter moves at the event, never from a
        // sampler — the same lesson as FIND-920: a number that only moves when
        // someone remembers to sample is not evidence of anything.
        crate::metrics::record_cache_warmer_prefetch_hit();
    }

    /// Co-access pairs currently tracked — the table's size, not its events.
    ///
    /// `FIND-935`: read by the probe that decides whether the write on the read
    /// path has a consumer, so the answer is a number and not an opinion.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn pair_count(&self) -> usize {
        self.pair_count.load(Ordering::Relaxed)
    }

    /// Prefetch hits so far (`FIND-935`): the only evidence that anything ever
    /// reads the co-access table on a real workload.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn prefetch_hits_snapshot(&self) -> u64 {
        self.prefetch_hits.load(Ordering::Relaxed)
    }

    /// Prefetch attempts so far (`FIND-939`): warm ids this instance handed to
    /// the read path, i.e. the work it caused.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn prefetch_attempts_snapshot(&self) -> u64 {
        self.prefetch_attempts.load(Ordering::Relaxed)
    }

    /// Decay old co-access patterns by halving all counts.
    /// Entries that fall to 0 are removed.
    /// Called by `record_co_access()` every 1000 events.
    ///
    /// REVIEW-09: if the decay shrinks the surviving table back under the
    /// cap, the saturation latch is lifted so new pairs can be learned again
    /// (the latch must not be monotonic on long-running servers). This runs
    /// at most once per 1000 events, so there is one latch transition per
    /// threshold crossing — no thrashing.
    #[tracing::instrument(skip(self), level = "debug")]
    pub fn decay(&self) {
        let mut table = self.co_access.write();
        table.retain(|_, related| {
            related.retain(|_, count| {
                *count /= 2;
                *count > 0
            });
            !related.is_empty()
        });
        // Reconcile the pair counter with what actually survived the decay.
        let total: usize = table.values().map(|m| m.len()).sum();
        self.pair_count.store(total, Ordering::Relaxed);
        if total < self.max_pairs && self.saturated.load(Ordering::Relaxed) {
            self.saturated.store(false, Ordering::Relaxed);
        }
    }

    /// Return the top-layer node IDs from an HNSW graph.
    ///
    /// The top layer of HNSW contains the entry point and its neighbors at
    /// the highest layer — these are the first nodes touched on every search
    /// and should be kept hot in cache.
    pub fn hnsw_top_layer_ids(hnsw: &dyn crate::index_port::IndexPort) -> Vec<u128> {
        let ep = match hnsw.entry_point() {
            Some(id) => id,
            None => return Vec::new(),
        };
        let max_layer = hnsw.max_layer();
        if max_layer == 0 {
            return vec![ep];
        }
        let mut ids = vec![ep];
        for nid in hnsw.layer_neighbors(ep, max_layer) {
            if !ids.contains(&nid) {
                ids.push(nid);
            }
        }
        ids
    }

    /// Read current metrics and update Prometheus gauges.
    ///
    /// `FIND-939`: test-only. The production numbers come from
    /// `OperationalMetricsSnapshot::cache_warmer_prefetch_hits` /
    /// `cache_warmer_prefetch_attempts`, incremented where the events happen.
    #[cfg(test)]
    pub fn metrics(&self) -> CacheWarmerMetrics {
        let table = self.co_access.read();
        let total_pairs: usize = table.values().map(|m| m.len()).sum();
        let m = CacheWarmerMetrics {
            tracked_nodes: table.len(),
            total_pairs,
            total_events: self.total_events.load(Ordering::Relaxed),
            prefetch_attempts: self.prefetch_attempts.load(Ordering::Relaxed),
            prefetch_hits: self.prefetch_hits.load(Ordering::Relaxed),
        };
        crate::metrics::record_cache_warmer_metrics(m);
        m
    }

    /// Clear all tracked co-access data.
    /// ponytail: kept `#[allow(dead_code)]` — no external caller yet, added for
    /// tests and manual reset; becomes live when cache warmer reset API is exposed.
    #[allow(dead_code)]
    pub fn clear(&self) {
        self.co_access.write().clear();
        self.total_events.store(0, Ordering::Relaxed);
        self.prefetch_attempts.store(0, Ordering::Relaxed);
        self.prefetch_hits.store(0, Ordering::Relaxed);
        self.pair_count.store(0, Ordering::Relaxed);
        self.saturated.store(false, Ordering::Relaxed);
    }
}

impl Default for CacheWarmer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_record_and_suggest() {
        let warmer = CacheWarmer::with_config(2, 5);

        // Record co-access: [1,2,3] together 3 times
        for _ in 0..3 {
            warmer.record_co_access(&[1, 2, 3]);
        }

        // After 3 co-accesses of (1,2) and (1,3), suggesting for 1 should return 2 and 3
        let cache = |_| false; // nothing in cache
        let warm = warmer.suggest_warm_ids(1, cache);
        assert!(warm.contains(&2), "should suggest co-accessed node 2");
        assert!(warm.contains(&3), "should suggest co-accessed node 3");
        assert_eq!(warm.len(), 2);
    }

    #[test]
    fn test_min_accesses_threshold() {
        let warmer = CacheWarmer::with_config(5, 10);

        // Record co-access only 3 times — below threshold of 5
        for _ in 0..3 {
            warmer.record_co_access(&[1, 2]);
        }

        let warm = warmer.suggest_warm_ids(1, |_| false);
        assert!(
            warm.is_empty(),
            "should not prefetch below min_accesses threshold"
        );
    }

    #[test]
    fn test_cache_contains_filter() {
        let warmer = CacheWarmer::with_config(1, 10);

        for _ in 0..3 {
            warmer.record_co_access(&[1, 2, 3]);
        }

        // Node 2 is already in cache, should only suggest node 3
        let warm = warmer.suggest_warm_ids(1, |id| id == 2);
        assert_eq!(warm, vec![3], "should skip already-cached node 2");
    }

    #[test]
    fn test_max_prefetch_limit() {
        let warmer = CacheWarmer::with_config(1, 2); // max 2

        for _ in 0..3 {
            warmer.record_co_access(&[1, 2, 3, 4, 5]);
        }

        let warm = warmer.suggest_warm_ids(1, |_| false);
        assert!(warm.len() <= 2, "should respect max_prefetch limit");
    }

    #[test]
    fn test_decay() {
        let warmer = CacheWarmer::with_config(1, 10);

        for _ in 0..4 {
            warmer.record_co_access(&[1, 2]);
        }

        // Before decay: count is 4
        let warm_before = warmer.suggest_warm_ids(1, |_| false);
        assert_eq!(warm_before.len(), 1);

        // After decay: count becomes 2, still >= 1
        warmer.decay();
        let warm_after = warmer.suggest_warm_ids(1, |_| false);
        assert_eq!(warm_after.len(), 1, "decayed but still above threshold");

        // Second decay: count becomes 1, still >= 1
        warmer.decay();
        let warm_after2 = warmer.suggest_warm_ids(1, |_| false);
        assert_eq!(warm_after2.len(), 1);

        // Third decay: count becomes 0, removed
        warmer.decay();
        let warm_after3 = warmer.suggest_warm_ids(1, |_| false);
        assert!(warm_after3.is_empty(), "decayed to 0, should be removed");
    }

    #[test]
    fn test_metrics() {
        let warmer = CacheWarmer::with_config(1, 10);
        warmer.record_co_access(&[1, 2, 3]);
        warmer.record_co_access(&[4, 5]);

        let m = warmer.metrics();
        assert_eq!(m.total_events, 2);
        assert!(m.tracked_nodes > 0);
        assert!(m.total_pairs > 0);
        // FIND-939: recording co-access is not prefetching. Nothing was handed
        // to the read path, so both halves of the pair must still be zero.
        assert_eq!(m.prefetch_attempts, 0);
        assert_eq!(m.prefetch_hits, 0);
    }

    #[test]
    fn test_pair_cap_saturates_and_stops_learning() {
        // Cap of 6 pairs: [1,2,3] inserts 3 pairs, [4,5] inserts 1 more = 4.
        // [6,7,8] would insert 3 more (total 7 > 6) → saturates mid-call.
        let warmer = CacheWarmer::with_config_and_cap(1, 10, 6);
        warmer.record_co_access(&[1, 2, 3]);
        warmer.record_co_access(&[4, 5]);
        assert!(!warmer.saturated.load(Ordering::Relaxed));
        assert_eq!(warmer.metrics().total_pairs, 4);

        // Cross the cap: [6,7,8] adds pairs (6,7),(6,8),(7,8) → total 7 ≥ 6.
        warmer.record_co_access(&[6, 7, 8]);
        assert!(warmer.saturated.load(Ordering::Relaxed));

        // A brand-new pair (9,10) must NOT be learned once saturated.
        let before = warmer.metrics().total_pairs;
        warmer.record_co_access(&[9, 10]);
        assert_eq!(
            warmer.metrics().total_pairs,
            before,
            "saturated warmer must not grow"
        );

        // Existing pairs still get refreshed (count bump, no new memory).
        warmer.record_co_access(&[1, 2]);
        assert_eq!(
            warmer.metrics().total_pairs,
            before,
            "refresh must not grow table"
        );
    }

    #[test]
    fn test_clear_resets_saturation() {
        let warmer = CacheWarmer::with_config_and_cap(1, 10, 1);
        warmer.record_co_access(&[1, 2]); // 1 pair ≥ cap 1 → saturated
        assert!(warmer.saturated.load(Ordering::Relaxed));
        warmer.clear();
        assert!(!warmer.saturated.load(Ordering::Relaxed));
        assert_eq!(warmer.metrics().total_pairs, 0);
    }

    // REVIEW-09: the saturation latch must not be monotonic. Decay shrinks the
    // table; once it fits under the cap again the warmer has to resume learning
    // new pairs, otherwise warming silently degrades on long-running servers.

    #[test]
    fn test_decay_below_cap_resets_saturation_and_learning_resumes() {
        let warmer = CacheWarmer::with_config_and_cap(1, 10, 2);
        warmer.record_co_access(&[1, 2]);
        warmer.record_co_access(&[3, 4]); // total 2 >= cap → saturates
        assert!(warmer.saturated.load(Ordering::Relaxed));

        // While saturated: brand-new pairs are NOT learned.
        warmer.record_co_access(&[9, 10]);
        assert_eq!(warmer.metrics().total_pairs, 2);

        // Decay halves counts (1→0) and removes both pairs → total 0 < cap.
        warmer.decay();
        assert_eq!(warmer.metrics().total_pairs, 0);
        assert!(
            !warmer.saturated.load(Ordering::Relaxed),
            "latch must reset once post-decay total < max_pairs"
        );

        // Learning resumes with fresh pairs...
        warmer.record_co_access(&[5, 6]);
        assert_eq!(warmer.metrics().total_pairs, 1);
        assert!(!warmer.saturated.load(Ordering::Relaxed));

        // ...and re-saturates when crossing the cap again (full cycle).
        warmer.record_co_access(&[7, 8]);
        assert_eq!(warmer.metrics().total_pairs, 2);
        assert!(warmer.saturated.load(Ordering::Relaxed));
    }

    #[test]
    fn test_no_thrash_latch_persists_while_post_decay_total_at_cap() {
        let warmer = CacheWarmer::with_config_and_cap(1, 10, 2);
        warmer.record_co_access(&[1, 2]);
        warmer.record_co_access(&[3, 4]); // total 2 >= cap → saturates
        assert!(warmer.saturated.load(Ordering::Relaxed));

        // Refresh-only bumps both counts to 4 while saturated.
        for _ in 0..3 {
            warmer.record_co_access(&[1, 2]);
            warmer.record_co_access(&[3, 4]);
        }
        assert_eq!(warmer.metrics().total_pairs, 2);

        // Decay: 4→2, both survive, total 2 >= cap → latch stays set.
        warmer.decay();
        assert!(
            warmer.saturated.load(Ordering::Relaxed),
            "post-decay total at cap must keep the latch set"
        );
        // Decay again: 2→1, both survive, total 2 >= cap → latch stays set.
        warmer.decay();
        assert!(warmer.saturated.load(Ordering::Relaxed));

        // Final decay: 1→0 removes everything → ONE reset transition.
        warmer.decay();
        assert!(!warmer.saturated.load(Ordering::Relaxed));
    }

    #[test]
    fn test_hnsw_top_layer_no_nodes() {
        let hnsw = crate::index::CPIndex::new();
        let ids = CacheWarmer::hnsw_top_layer_ids(&hnsw);
        assert!(ids.is_empty(), "empty HNSW should return empty");
    }

    // ── FIND-939: the pair that makes "does the warmer pay?" answerable ──

    /// A hit has to be visible as a hit: one id handed out, one materialized.
    ///
    /// The sequence below is the production one — `suggest_warm_ids` hands the
    /// id to `prefetch_related`, which materializes it and calls
    /// `record_prefetch_hit()`. The precondition assert is not decoration: the
    /// FIND-935 lane wrote a probe that read `prefetch_hits 0 -> 0` because the
    /// *all-hits* branch returned before the mechanism was ever touched, so
    /// "the counter did not move" and "the subject was never reachable" looked
    /// identical. If the warmer ever stops handing this id out, this test must
    /// fail at the precondition, not pass by counting nothing.
    #[test]
    fn test_prefetch_hit_moves_the_pair() {
        let warmer = CacheWarmer::with_config(1, 8);
        for _ in 0..2 {
            warmer.record_co_access(&[1, 2]);
        }

        let before = crate::metrics::operational_metrics_snapshot();
        let attempts_before = warmer.prefetch_attempts_snapshot();
        let hits_before = warmer.prefetch_hits_snapshot();

        let handed_out = warmer.suggest_warm_ids(1, |_| false);
        assert_eq!(
            handed_out,
            vec![2u128],
            "precondition: the warmer must hand out id 2, or nothing below can move"
        );
        warmer.record_prefetch_hit();

        assert_eq!(
            warmer.prefetch_attempts_snapshot() - attempts_before,
            1,
            "one id handed out must be one attempt"
        );
        assert_eq!(
            warmer.prefetch_hits_snapshot() - hits_before,
            1,
            "one recorded hit must be one hit"
        );

        let after = crate::metrics::operational_metrics_snapshot();
        assert!(
            after.cache_warmer_prefetch_attempts > before.cache_warmer_prefetch_attempts,
            "attempts must be visible on the snapshot, not just on the warmer"
        );
        assert!(
            after.cache_warmer_prefetch_hits > before.cache_warmer_prefetch_hits,
            "hits must be visible on the snapshot, not just on the warmer"
        );
    }

    /// The miss: the warmer is consulted, the table has the pair, and it still
    /// hands out nothing (below `min_accesses`). Neither counter may move.
    ///
    /// `assert!(pair_count() > 0)` is the reachability precondition — the empty
    /// result has to come from the threshold, not from an empty table, or this
    /// test would prove nothing (the FIND-935 trap again).
    #[test]
    fn test_prefetch_miss_moves_neither_counter() {
        let warmer = CacheWarmer::with_config(3, 8);
        for _ in 0..2 {
            warmer.record_co_access(&[1, 2]);
        }
        assert!(
            warmer.pair_count() > 0,
            "precondition: the pair must exist, or the miss is unreachable"
        );

        let attempts_before = warmer.prefetch_attempts_snapshot();
        let hits_before = warmer.prefetch_hits_snapshot();

        let handed_out = warmer.suggest_warm_ids(1, |_| false);
        assert!(
            handed_out.is_empty(),
            "precondition: 2 records < min_accesses 3, the warmer must keep quiet"
        );

        assert_eq!(
            warmer.prefetch_attempts_snapshot(),
            attempts_before,
            "a consult that hands out nothing must not count as work caused"
        );
        assert_eq!(
            warmer.prefetch_hits_snapshot(),
            hits_before,
            "nothing was handed out, so nothing can have landed"
        );
    }

    /// A consult that only finds ids already in the cache hands out nothing and
    /// must not be counted as an attempt either: no materialization is coming.
    #[test]
    fn test_prefetch_attempts_skip_already_cached_ids() {
        let warmer = CacheWarmer::with_config(1, 8);
        for _ in 0..2 {
            warmer.record_co_access(&[1, 2]);
        }
        let attempts_before = warmer.prefetch_attempts_snapshot();

        let handed_out = warmer.suggest_warm_ids(1, |id| id == 2);
        assert!(
            handed_out.is_empty(),
            "precondition: id 2 is cached, so there is nothing to prefetch"
        );
        assert_eq!(
            warmer.prefetch_attempts_snapshot(),
            attempts_before,
            "a filtered-out candidate costs no materialization, so it is no attempt"
        );
    }
}
