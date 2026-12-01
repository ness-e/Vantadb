//! `FIND-935` — the co-access write inside the read path, and its consumer.
//!
//! `FIND-932` left the number: `record_co_access(75 ids)` is 18 % of the
//! hydration, with the gate shrinking the batch to 15 as a side effect rather
//! than as a fix. This module measures the mechanism itself at the batch sizes
//! the read path can hand it, then measures **who reads the result** — before
//! deciding what to do with it.
//!
//! Outcome: `get_many_where` no longer records co-access. The three tests below
//! are the standing evidence for that decision, not a snapshot of it.
//!
//! Run with `cargo nextest run -p vantadb --profile audit -E 'test(find935)'`
//! `--success-output immediate` to see the tables; the assertions are the
//! durable part.

use super::*;
use crate::cache_warmer::CacheWarmer;
use web_time::Instant;

fn engine_with_nodes(n: u128) -> StorageEngine {
    let engine = in_memory_engine();
    for id in 0..n {
        let mut node = UnifiedNode::new(id);
        // Non-zero norm: the index rejects a zero-norm vector under cosine.
        node.vector =
            crate::node::VectorRepresentations::Full(vec![1.0 + id as f32, 0.5, 0.25, 0.125]);
        engine.insert(&node).expect("insert node");
    }
    engine
}

fn median_us(mut samples: Vec<f64>) -> f64 {
    samples.sort_by(|a, b| a.partial_cmp(b).expect("finite"));
    samples[samples.len() / 2]
}

/// Run `n` **cold** batches over the same window.
///
/// The cache has to be dropped between calls or the fixture cannot reproduce
/// its own subject: `get_many` returns at the all-hits branch before anything
/// else, so repeats on a warm cache exercise the cheap path only. That is the
/// `FIND-915` trap again (`FIELD_NAMESPACE`): a probe that cannot reach the
/// code it is probing.
fn cold_batches(engine: &StorageEngine, batch: &[u128], n: usize) {
    for _ in 0..n {
        engine.cache.volatile.write().clear();
        assert_eq!(engine.get_many(batch).expect("get_many").len(), batch.len());
    }
}

/// Cost of `record_co_access` alone, by batch length — the piece the read path
/// used to pay on every batch it materialized.
///
/// Two numbers per size, because they answer different questions: a **fresh**
/// table pays the allocation of every pair (the cost the read path pays the
/// first time it sees a batch), while a **warm** table pays only the hash
/// probes and increments (what every later identical batch pays).
#[test]
fn find935_record_co_access_cost_by_batch_size() {
    const ITERS: usize = 40;
    println!("\n  n     pairs    fresh_us   warm_us");
    for n in [15usize, 40, 75, 200, 400] {
        let ids: Vec<u128> = (0..n as u128).collect();
        let pairs = n * (n - 1) / 2;

        let mut fresh = Vec::with_capacity(ITERS);
        for _ in 0..ITERS {
            let warmer = CacheWarmer::with_config(3, 8);
            let t = Instant::now();
            warmer.record_co_access(&ids);
            fresh.push(t.elapsed().as_secs_f64() * 1e6);
            assert_eq!(warmer.pair_count(), pairs, "n={n} learns n(n-1)/2 pairs");
        }

        let warmer = CacheWarmer::with_config(3, 8);
        warmer.record_co_access(&ids); // settle the table, allocation out of the way
        let mut warm = Vec::with_capacity(ITERS);
        for _ in 0..ITERS {
            let t = Instant::now();
            warmer.record_co_access(&ids);
            warm.push(t.elapsed().as_secs_f64() * 1e6);
        }

        println!(
            "  {n:<5} {pairs:<8} {:>8.1}   {:>8.1}",
            median_us(fresh),
            median_us(warm)
        );
    }
}

/// The same batch through the real read path: `get_many(200 ids)`, cold.
///
/// Cold is the shape that used to pay the co-access write: a later call on the
/// same ids is served entirely from the `FIND-936` read-through fill and
/// returns at the all-hits branch before any of it.
#[test]
fn find935_get_many_200_ids() {
    const SAMPLES: usize = 5;
    let ids: Vec<u128> = (0..200u128).collect();

    let mut samples = Vec::with_capacity(SAMPLES);
    for _ in 0..SAMPLES {
        let engine = engine_with_nodes(400); // untimed: fixture
        let t = Instant::now();
        let out = engine.get_many(&ids).expect("get_many cold");
        samples.push(t.elapsed().as_secs_f64() * 1e6);
        assert_eq!(out.len(), 200, "every id materializes");
    }
    println!(
        "\n  get_many(200 ids) cold p50={:.1}us  (n_min={:.1}, n_max={:.1})",
        median_us(samples.clone()),
        samples.iter().cloned().fold(f64::INFINITY, f64::min),
        samples.iter().cloned().fold(0.0, f64::max)
    );
}

/// `get_many` writes no co-access, and needs none: `FIND-936` already puts
/// every node it returns in the volatile cache.
///
/// The table's single reader is `prefetch_related` (via `suggest_warm_ids`),
/// and it is reached only from a single-id `get()` on a cache miss — never from
/// this batch. So the write was pure cost on the batch and a different call
/// shape's business.
#[test]
fn find935_get_many_records_no_co_access() {
    let engine = engine_with_nodes(100);
    let batch: Vec<u128> = (0..75u128).collect();

    cold_batches(&engine, &batch, 4);

    assert_eq!(
        engine.cache.warmer.pair_count(),
        0,
        "get_many must not teach the warmer — the search legs do that, from the \
         ids they actually serve"
    );

    let cached = engine.cache.volatile.read();
    assert!(
        batch.iter().all(|id| cached.contains_key(id)),
        "FIND-936: the batch is served from cache afterwards, so the warmer had \
         nothing left to warm anyway"
    );
    drop(cached);

    let hits_before = engine.cache.warmer.prefetch_hits_snapshot();
    for &id in &batch {
        assert!(engine.get(id).expect("get").is_some());
    }
    assert_eq!(
        engine.cache.warmer.prefetch_hits_snapshot(),
        hits_before,
        "every get() after the batch is a cache hit, so prefetch never runs"
    );
}

/// What the warmer is worth once the pairs are known — the other half of the
/// decision.
///
/// Fed explicitly, because the producer is no longer `get_many`: the search
/// legs record the ids they served, and this is their input. Two runs over the
/// same workload and fixture, differing only in whether the warmer may see
/// those pairs, so the delta is the consumer's whole contribution.
#[test]
fn find935_prefetch_after_losing_the_batch_cache() {
    const SAMPLES: usize = 5;
    let batch: Vec<u128> = (0..75u128).collect();

    // (gets_served_from_cache, us, prefetch_hits)
    let run = |feed_warmer: bool| -> (usize, f64, u64) {
        let engine = engine_with_nodes(100);
        cold_batches(&engine, &batch, 4);
        // Lose the read-through fill the way a write or an eviction would.
        engine.cache.volatile.write().clear();

        engine.cache.warmer.clear();
        if feed_warmer {
            // `min_accesses = 3`, so three records clear the threshold.
            for _ in 0..3 {
                engine.cache.warmer.record_co_access(&batch);
            }
            assert!(
                !engine
                    .cache
                    .warmer
                    .suggest_warm_ids(0, |_| false)
                    .is_empty(),
                "precondition: co-access for id 0 must be above min_accesses"
            );
        } else {
            assert!(
                engine
                    .cache
                    .warmer
                    .suggest_warm_ids(0, |_| false)
                    .is_empty(),
                "precondition: with the table cleared the warmer suggests nothing"
            );
        }

        let hits_before = engine.cache.warmer.prefetch_hits_snapshot();
        let cached_before = engine.cache.volatile.read().len();
        let t = Instant::now();
        let mut served = 0usize;
        for &id in &batch {
            let in_cache = engine.cache.volatile.read().contains_key(&id);
            assert!(engine.get(id).expect("get").is_some());
            if in_cache {
                served += 1;
            }
        }
        let us = t.elapsed().as_secs_f64() * 1e6;
        let hits = engine.cache.warmer.prefetch_hits_snapshot() - hits_before;
        let grew = (engine.cache.volatile.read().len() - cached_before) as u64;
        assert_eq!(hits, grew, "a prefetch hit is exactly one new cache entry");
        (served, us, hits)
    };

    let mut with = Vec::with_capacity(SAMPLES);
    let mut without = Vec::with_capacity(SAMPLES);
    for _ in 0..SAMPLES {
        with.push(run(true));
        without.push(run(false));
    }
    let med = |v: &[(usize, f64, u64)], f: fn(&(usize, f64, u64)) -> f64| {
        median_us(v.iter().map(f).collect())
    };
    let (s_on, s_off) = (med(&with, |x| x.0 as f64), med(&without, |x| x.0 as f64));
    let (t_on, t_off) = (med(&with, |x| x.1), med(&without, |x| x.1));
    let h_on = med(&with, |x| x.2 as f64);

    println!(
        "\n  75 gets after losing the batch cache (p50 of {SAMPLES}):\n    \
         prefetch ON : served_from_cache={s_on:.0}/75  hits={h_on:.0}  {t_on:.0}us\n    \
         prefetch OFF: served_from_cache={s_off:.0}/75                {t_off:.0}us\n    \
         delta       : {:.1}%",
        (t_on - t_off) / t_off * 100.0
    );

    // The warmer serves most of the pass from cache — by materializing those
    // same nodes up front, so the materializations are unchanged and the pass
    // is slower. The *mechanism* is asserted, not the clock: `served == hits`
    // means every get the warmer saved it paid for with one materialization of
    // its own, so total work is identical and prefetch can only add overhead.
    // Only a caller that reads a node and then abandons most of its partners
    // can come out ahead.
    assert!(
        s_on > s_off,
        "the warmer must actually populate the cache, or this measures nothing"
    );
    assert_eq!(
        s_on as u64, h_on as u64,
        "each cache-served get costs one prefetch materialization: the warmer \
         moves work, it does not remove it"
    );
}
