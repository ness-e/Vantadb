// ponytail: benchmark harness — expect/unwrap on statically-known-good setup
// calls (insert/add_edge/sort of non-empty f32 slices), same class as benches/*.
#![allow(clippy::expect_used, clippy::unwrap_used)]
//! GraphRAG reproducible benchmark (MKT-16).
//!
//! Measures REAL metrics on the public `GraphRagPipeline` API:
//!   - Index time (insert N nodes + edges + flush)
//!   - Query latency p50/p95/mean over M queries
//!   - Latency-per-hop delta (hops=0..3)
//!   - Token Reduction vs plain RAG baseline
//!     TR = 1 - Tokens_GraphRAG / Tokens_RAG
//!     where RAG baseline = same pipeline with expansion_hops=0 (seeds only,
//!     no graph expansion, no relationship section).
//!   - Support-Recall@k (FIND-678): each multi-hop question is seeded at node X
//!     and its golden support is the shortest path X→Y COMPUTED from the same
//!     generator that writes the edges (no external qrels, no network):
//!     `Support-Recall@k = |retrieved(k) ∩ golden_support| / |golden_support|`.
//!     `k` is `GraphRagPipeline::retrieval_top_k` and `retrieved` is the id set
//!     of `GraphRagResult.nodes` (the context actually handed to the model).
//!     A second pass with `k = max_expansion_nodes` reports the expansion
//!     reach (ranking-independent diagnostic).
//!     Measured values are PINNED at the default scale: a change that lowers
//!     any of them fails the bench instead of printing a smaller number.
//!
//! Token counting is a whitespace-split proxy (documented in the report;
//! NOT a real tokenizer — treat all token numbers as approximate).
//!
//! Run:  cargo run --release --example graphrag_bench [-- <nodes> <queries>]
//! Env:  GRAPHRAG_BENCH_OUT=path.json  (optional JSON report)
//!
//! Methodology: deterministic corpus (seeded LCG, no external RNG dep),
//! fresh temp DB per run, 10 warmup queries, median aggregation.
//!
//! Known status (2026-08-05, MKT-16 run): on Windows x86_64 in `--release`,
//! the search phase (vector queries over the built graph) reproducibly hit a
//! stack overflow in the engine, even for a 20-node/8-edge DAG corpus and a
//! 256 MB benchmark-thread stack.
//! **Update 2026-10-29: RESOLVED** — engine fixes since August removed the
//! overflow; the default scale (3000 nodes / 100 queries) runs clean.
//! Results published in `docs/user/blog/graphrag-benchmark.md`.

use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use vantadb::graphrag::pipeline::GraphRagPipeline;
use vantadb::{Embedded, MemoryInput};

// ── Deterministic corpus ────────────────────────────────────────────────────

struct Lcg(u64);

impl Lcg {
    fn next_u64(&mut self) -> u64 {
        // Numerical Recipes LCG: x = (x * 6364136223846793005 + 1442695040888963407) mod 2^64
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0
    }

    fn f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// Topic vocabulary so queries have a real lexical + semantic signal.
const TOPICS: &[&str] = &[
    "vector database",
    "graph traversal",
    "hybrid search",
    "approximate nearest neighbor",
    "knowledge graph",
    "crash recovery",
    "full text search",
    "semantic memory",
];

/// Deterministic corpus plus the bookkeeping needed to compute golden support.
///
/// `out_edges` mirrors exactly the edges written to the database (same order,
/// same labels), so a golden path derived from it is a real path in the graph
/// the pipeline expands over. Recording it changes nothing the DB sees.
struct Corpus {
    ids: Vec<u128>,
    contents: Vec<String>,
    vectors: Vec<Vec<f32>>,
    out_edges: Vec<Vec<(usize, &'static str)>>,
}

/// Build a deterministic corpus of `n` nodes: `n_topics` clusters, each node
/// belongs to one cluster; edges within a cluster (chain + hub) plus sparse
/// cross-cluster edges, so expansion has real graph structure to traverse.
fn build_corpus(
    db: &Embedded,
    ns: &str,
    n: usize,
    n_topics: usize,
    edges_per_node: usize,
) -> Corpus {
    let mut rng = Lcg(0x5EED_CAFE);
    let mut corpus = Corpus {
        ids: Vec::with_capacity(n),
        contents: Vec::with_capacity(n),
        vectors: Vec::with_capacity(n),
        out_edges: vec![Vec::new(); n],
    };

    for i in 0..n {
        let topic = i % n_topics;
        // Cluster centroid on the unit sphere (dim = 32).
        let mut vec = vec![0.0f32; 32];
        let _ = (rng.f32() * std::f32::consts::TAU).sin(); // advance RNG deterministically
        vec[topic] = 1.0;
        vec[(topic + 1) % n_topics] = 0.6;
        // Add small noise around the centroid, then normalize.
        for x in vec.iter_mut() {
            *x += (rng.f32() - 0.5) * 0.15;
        }
        let norm: f32 = vec.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
        for x in vec.iter_mut() {
            *x /= norm;
        }

        let content = format!(
            "{}: document {} about {} and topic {} with keyword {}",
            TOPICS[topic],
            i,
            TOPICS[topic],
            topic,
            rng.next_u64() % 1000
        );

        let mut input = MemoryInput::new(ns, format!("doc-{i}"), &content);
        input.vector = Some(vec.clone());
        let node_id = db.put(input).expect("put").node_id;
        corpus.ids.push(node_id);
        corpus.contents.push(content);
        corpus.vectors.push(vec);
    }

    // Edges: DAG — forward chain within cluster + hub to next cluster + random
    // forward extra edges. Never references a smaller id, so the corpus is a
    // strict directed acyclic graph (matches the engine's tested path).
    let mut rng = Lcg(0xEDCE5); // hex seed ("EDGE5" — the G is not a hex digit)
    for i in 0..n {
        let topic = i % n_topics;
        let next = i + 1;
        if next < n && next % n_topics == topic {
            db.add_edge(corpus.ids[i], corpus.ids[next], "related", Some(1.0), None)
                .expect("add_edge chain");
            corpus.out_edges[i].push((next, "related"));
        }
        if i % n_topics == 0 {
            let hub_target = i + n_topics;
            if hub_target < n {
                db.add_edge(
                    corpus.ids[i],
                    corpus.ids[hub_target],
                    "hub",
                    Some(0.8),
                    None,
                )
                .expect("add_edge hub");
                corpus.out_edges[i].push((hub_target, "hub"));
            }
        }
        for _ in 0..edges_per_node {
            let remaining = n - i - 1;
            if remaining > 0 {
                let j = i + 1 + ((rng.next_u64() as usize) % remaining);
                if j < n {
                    db.add_edge(corpus.ids[i], corpus.ids[j], "misc", Some(0.5), None)
                        .expect("add_edge misc");
                    corpus.out_edges[i].push((j, "misc"));
                }
            }
        }
    }

    corpus
}

// ── Golden multi-hop support ─────────────────────────────────────────────────

/// Minimum graph distance from the seed to the golden target: with 3 hops the
/// target is unreachable at hops=0,1,2, so the recall curve measures expansion.
const GOLDEN_MIN_HOPS: usize = 3;

/// Maximum BFS depth when looking for a golden target (small graphs may have
/// no node at `GOLDEN_MIN_HOPS`).
const GOLDEN_MAX_DEPTH: usize = 6;

/// One multi-hop question: the query is the seed document itself (its text and
/// vector), and the golden support is the path the pipeline must walk to reach
/// the target document. Nothing about the target leaks into the query.
struct GoldenQuestion {
    text: String,
    vector: Vec<f32>,
    /// Node indices on the golden path, endpoints included.
    support: Vec<usize>,
    /// Edge labels walked, for the hub/misc coverage report.
    edge_kinds: Vec<&'static str>,
}

/// Shortest path from `from` to the first level at depth `min_hops` (or the
/// first deeper level that has nodes), preferring a target in a different topic
/// so vector/lexical seed search cannot retrieve it for free.
///
/// Returns the node indices of the path (endpoints included) and the edge
/// labels walked, or `None` when the graph has no node at that depth.
fn golden_path(
    corpus: &Corpus,
    from: usize,
    min_hops: usize,
    n_topics: usize,
) -> Option<(Vec<usize>, Vec<&'static str>)> {
    let n = corpus.ids.len();
    let mut parent: Vec<Option<(usize, &'static str)>> = vec![None; n];
    let mut seen: Vec<bool> = vec![false; n];
    seen[from] = true;
    let mut frontier = vec![from];

    for depth in 1..=GOLDEN_MAX_DEPTH {
        let mut next: Vec<usize> = Vec::new();
        for &node in &frontier {
            for &(target, label) in &corpus.out_edges[node] {
                if !seen[target] {
                    seen[target] = true;
                    parent[target] = Some((node, label));
                    next.push(target);
                }
            }
        }
        if next.is_empty() {
            return None;
        }
        if depth >= min_hops {
            let target = next
                .iter()
                .copied()
                .find(|&j| j % n_topics != from % n_topics)
                .unwrap_or(next[0]);
            return Some(walk_back(&parent, from, target));
        }
        frontier = next;
    }
    None
}

/// Reconstruct the BFS path `from → target` (endpoints included) with labels.
fn walk_back(
    parent: &[Option<(usize, &'static str)>],
    from: usize,
    target: usize,
) -> (Vec<usize>, Vec<&'static str>) {
    let mut nodes = vec![target];
    let mut labels = Vec::new();
    let mut current = target;
    while current != from {
        let (previous, label) = parent[current].expect("BFS parent exists on the path");
        nodes.push(previous);
        labels.push(label);
        current = previous;
    }
    nodes.reverse();
    labels.reverse();
    (nodes, labels)
}

/// One golden question per query slot: seed = `q % n`, query = the seed's own
/// text + vector, golden support = path from the seed to a target at
/// `GOLDEN_MIN_HOPS`. Slots without a path are skipped and reported.
fn build_golden_questions(
    corpus: &Corpus,
    m: usize,
    n_topics: usize,
    min_hops: usize,
) -> Vec<GoldenQuestion> {
    let n = corpus.ids.len();
    if n == 0 {
        return Vec::new();
    }
    let mut questions = Vec::with_capacity(m);
    for q in 0..m {
        let seed = q % n;
        let Some((support, edge_kinds)) = golden_path(corpus, seed, min_hops, n_topics) else {
            continue;
        };
        questions.push(GoldenQuestion {
            text: corpus.contents[seed].clone(),
            vector: corpus.vectors[seed].clone(),
            support,
            edge_kinds,
        });
    }
    questions
}

/// `|retrieved ∩ support| / |support|` over node ids.
fn support_recall(retrieved: &HashSet<u128>, support: &HashSet<u128>) -> f64 {
    if support.is_empty() {
        return 0.0;
    }
    support.iter().filter(|id| retrieved.contains(id)).count() as f64 / support.len() as f64
}

/// Pinned Support-Recall@k floors, measured 2026-12-23 with the plan row's
/// command (`cargo run --release --example graphrag_bench -- 3000 100`) after
/// RES-16 (query-aware personalized PageRank ranking; the pre-RES-16 values
/// were 0.2500/0.3025/0.3025/0.3025). Enforced only at that scale
/// (`PINNED_NODES`/`PINNED_QUERIES`): other scales are a different experiment
/// and are reported without pins.
const SUPPORT_RECALL_PINS: [(usize, f64); 4] = [(0, 0.2500), (1, 0.5025), (2, 0.5075), (3, 0.5075)];
/// Same floors for the reach diagnostic (`k = max_expansion_nodes`).
const SUPPORT_REACH_PINS: [(usize, f64); 4] = [(0, 0.2500), (1, 0.5050), (2, 0.7550), (3, 0.7550)];
const PINNED_NODES: usize = 3000;
const PINNED_QUERIES: usize = 100;
/// Default edges per node: the third argument changes the graph shape, so the
/// pins only hold for the default corpus.
const PINNED_EDGES_PER_NODE: usize = 2;

/// Fails when a measured recall drops below its pin (or a pinned hop was not
/// measured at all). Returning `Err` is what makes the assert real: the bench
/// exits non-zero instead of printing a smaller number.
fn check_pins(measured: &[(usize, f64)], pins: &[(usize, f64)]) -> Result<(), String> {
    for &(hops, pin) in pins {
        match measured.iter().find(|(h, _)| *h == hops) {
            Some(&(_, got)) if got + 1e-9 >= pin => {}
            Some((_, got)) => {
                return Err(format!(
                    "Support-Recall@k regressed at hops={hops}: measured {got:.4} < pinned {pin:.4}"
                ));
            }
            None => {
                return Err(format!(
                    "Support-Recall@k missing for hops={hops} (pin {pin:.4})"
                ));
            }
        }
    }
    Ok(())
}

/// Support-Recall@k + latency for one expansion depth.
struct HopRun {
    hops: usize,
    /// Support-Recall@`retrieval_top_k`: the context actually handed to the model.
    recall_at_k: f64,
    /// Support-Recall@`max_expansion_nodes` (all visited nodes): expansion reach,
    /// independent of the top-k ranking. Diagnostic, not the pinned metric.
    recall_reach: f64,
    lat_p50_ms: f64,
    lat_p95_ms: f64,
    lat_mean_ms: f64,
}

fn mean(xs: &[f64]) -> f64 {
    if xs.is_empty() {
        0.0
    } else {
        xs.iter().sum::<f64>() / xs.len() as f64
    }
}

// ── Metrics helpers ─────────────────────────────────────────────────────────

fn token_count(text: &str) -> usize {
    // Whitespace-split proxy. Documented as approximate, not a tokenizer.
    text.split_whitespace().count()
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() as f64 - 1.0) * p / 100.0).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

// ── Benchmark ───────────────────────────────────────────────────────────────

fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // Run on a thread with a large stack: the default 1 MB Windows stack can
    // overflow in the HNSW/serialization recursion during search (see AUDIT-04).
    // 256 MB removes the OS stack ceiling as a factor so we measure the engine,
    // not the runtime's default stack size.
    std::thread::Builder::new()
        .stack_size(256 * 1024 * 1024)
        .spawn(run_bench)?
        .join()
        .map_err(|e| {
            std::io::Error::other(
                e.downcast_ref::<&str>()
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| "benchmark thread panicked".into()),
            )
        })?
}

fn run_bench() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let args: Vec<String> = env::args().collect();
    let n: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(3000);
    let m: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(100);
    let edges_per_node: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(2);
    let n_topics = TOPICS.len();
    let ns = "graphrag_bench";

    let out_path = env::var("GRAPHRAG_BENCH_OUT").ok().map(PathBuf::from);

    // Hardware metadata (std-only; RAM is recorded manually in the doc).
    let os = std::env::consts::OS.to_string();
    let arch = std::env::consts::ARCH.to_string();
    let cpus = std::thread::available_parallelism()
        .map(|x| x.get())
        .unwrap_or(0);
    let cpu_model = env::var("PROCESSOR_IDENTIFIER").unwrap_or_else(|_| "unknown".into());

    let temp_dir = tempfile::tempdir()?;
    let db = Embedded::open(temp_dir.path())?;

    println!("=== GraphRAG benchmark (MKT-16) ===");
    println!(
        "corpus: {} nodes, {} topics, dim=32 | queries: {}",
        n, n_topics, m
    );
    println!(
        "hardware: os={} arch={} cpus={} cpu={}",
        os, arch, cpus, cpu_model
    );
    println!();

    // 1. Index phase.
    let t0 = Instant::now();
    let corpus = build_corpus(&db, ns, n, n_topics, edges_per_node);
    db.flush()?;
    let index_secs = t0.elapsed().as_secs_f64();
    println!(
        "index: {} nodes + edges in {:.3}s ({:.0} nodes/s)",
        n,
        index_secs,
        n as f64 / index_secs
    );

    // Deterministic query set: 3 queries per topic with text + near-centroid vector.
    let mut rng = Lcg(0xBEEF_0000);
    let mut queries: Vec<(String, Vec<f32>)> = Vec::with_capacity(m);
    for q in 0..m {
        let topic = q % n_topics;
        let mut vec = vec![0.0f32; 32];
        vec[topic] = 1.0;
        vec[(topic + 1) % n_topics] = 0.6;
        for x in vec.iter_mut() {
            *x += (rng.f32() - 0.5) * 0.1;
        }
        let norm: f32 = vec.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
        for x in vec.iter_mut() {
            *x /= norm;
        }
        queries.push((TOPICS[topic].to_string(), vec));
    }

    // 2. Warmup (not measured): 10 GraphRAG queries at hops=2.
    let warm = GraphRagPipeline {
        expansion_hops: 2,
        ..GraphRagPipeline::new()
    };
    for (text, vec) in queries.iter().take(10.min(m)) {
        let _ = warm.search(&db, ns, Some(text), Some(vec));
    }

    // 3. Measured phase: RAG baseline (hops=0) vs GraphRAG (hops=2).
    let rag_pipe = GraphRagPipeline {
        expansion_hops: 0,
        ..GraphRagPipeline::new()
    };
    let grag_pipe = GraphRagPipeline {
        expansion_hops: 2,
        ..GraphRagPipeline::new()
    };

    let mut rag_lat_ms: Vec<f64> = Vec::with_capacity(m);
    let mut grag_lat_ms: Vec<f64> = Vec::with_capacity(m);
    let mut rag_tokens: Vec<usize> = Vec::with_capacity(m);
    let mut grag_tokens: Vec<usize> = Vec::with_capacity(m);
    let mut seeds_found: Vec<usize> = Vec::with_capacity(m);
    let mut nodes_expanded: Vec<usize> = Vec::with_capacity(m);

    for (text, vec) in &queries {
        let t = Instant::now();
        let rag = rag_pipe.search(&db, ns, Some(text), Some(vec))?;
        rag_lat_ms.push(t.elapsed().as_secs_f64() * 1000.0);
        rag_tokens.push(token_count(&rag.context_text));

        let t = Instant::now();
        let grag = grag_pipe.search(&db, ns, Some(text), Some(vec))?;
        grag_lat_ms.push(t.elapsed().as_secs_f64() * 1000.0);
        grag_tokens.push(token_count(&grag.context_text));
        seeds_found.push(grag.stats.seeds_found);
        nodes_expanded.push(grag.stats.nodes_expanded);
    }

    // 4. Support-Recall@k and latency per expansion depth (hops=0..3) on the
    //    golden multi-hop questions. `retrieved` is the node id set of the
    //    returned context, exactly what the model would see.
    let k = GraphRagPipeline::new().retrieval_top_k;
    let golden = build_golden_questions(&corpus, m, n_topics, GOLDEN_MIN_HOPS);
    let mut edge_kinds: std::collections::BTreeMap<&'static str, usize> =
        std::collections::BTreeMap::new();
    let mut support_sizes: Vec<f64> = Vec::with_capacity(golden.len());
    for question in &golden {
        support_sizes.push(question.support.len() as f64);
        for kind in &question.edge_kinds {
            *edge_kinds.entry(*kind).or_default() += 1;
        }
    }

    let mut hop_runs: Vec<HopRun> = Vec::new();
    let max_expansion_nodes = GraphRagPipeline::new().max_expansion_nodes;
    for hops in [0usize, 1, 2, 3] {
        let pipe = GraphRagPipeline {
            expansion_hops: hops,
            ..GraphRagPipeline::new()
        };
        // Warm this depth once so the first measured query does not pay lazy
        // setup (same reason the topic-query phase warms up above).
        if let Some(first) = golden.first() {
            let _ = pipe.search(&db, ns, Some(&first.text), Some(&first.vector))?;
        }
        let mut lat_ms: Vec<f64> = Vec::with_capacity(golden.len());
        let mut recalls: Vec<f64> = Vec::with_capacity(golden.len());
        for question in &golden {
            let support: HashSet<u128> = question.support.iter().map(|&i| corpus.ids[i]).collect();
            let t = Instant::now();
            let result = pipe.search(&db, ns, Some(&question.text), Some(&question.vector))?;
            lat_ms.push(t.elapsed().as_secs_f64() * 1000.0);
            let retrieved: HashSet<u128> = result.nodes.iter().map(|node| node.id).collect();
            recalls.push(support_recall(&retrieved, &support));
        }
        // Reach: same pipeline with k = max_expansion_nodes returns every
        // visited node, so the recall stops measuring the ranking.
        let reach_pipe = GraphRagPipeline {
            expansion_hops: hops,
            retrieval_top_k: max_expansion_nodes,
            ..GraphRagPipeline::new()
        };
        let mut reach: Vec<f64> = Vec::with_capacity(golden.len());
        for question in &golden {
            let support: HashSet<u128> = question.support.iter().map(|&i| corpus.ids[i]).collect();
            let result =
                reach_pipe.search(&db, ns, Some(&question.text), Some(&question.vector))?;
            let retrieved: HashSet<u128> = result.nodes.iter().map(|node| node.id).collect();
            reach.push(support_recall(&retrieved, &support));
        }
        lat_ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
        hop_runs.push(HopRun {
            hops,
            recall_at_k: mean(&recalls),
            recall_reach: mean(&reach),
            lat_p50_ms: percentile(&lat_ms, 50.0),
            lat_p95_ms: percentile(&lat_ms, 95.0),
            lat_mean_ms: mean(&lat_ms),
        });
    }

    let measured_recalls: Vec<(usize, f64)> = hop_runs
        .iter()
        .map(|run| (run.hops, run.recall_at_k))
        .collect();
    let measured_reach: Vec<(usize, f64)> = hop_runs
        .iter()
        .map(|run| (run.hops, run.recall_reach))
        .collect();
    let pins_enforced =
        n == PINNED_NODES && m == PINNED_QUERIES && edges_per_node == PINNED_EDGES_PER_NODE;
    if pins_enforced {
        // The assert is the point: a regression must fail the run, not print.
        check_pins(&measured_recalls, &SUPPORT_RECALL_PINS)?;
        check_pins(&measured_reach, &SUPPORT_REACH_PINS)?;
    }

    // 5. Aggregate.
    rag_lat_ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
    grag_lat_ms.sort_by(|a, b| a.partial_cmp(b).unwrap());

    let rag_tok_avg = rag_tokens.iter().sum::<usize>() as f64 / m as f64;
    let grag_tok_avg = grag_tokens.iter().sum::<usize>() as f64 / m as f64;
    let token_reduction = 1.0 - grag_tok_avg / rag_tok_avg.max(1.0);

    println!();
    println!("--- query latency (ms) ---");
    println!(
        "rag_baseline : p50={:.3} p95={:.3} mean={:.3}",
        percentile(&rag_lat_ms, 50.0),
        percentile(&rag_lat_ms, 95.0),
        rag_lat_ms.iter().sum::<f64>() / m as f64
    );
    println!(
        "graphrag     : p50={:.3} p95={:.3} mean={:.3}",
        percentile(&grag_lat_ms, 50.0),
        percentile(&grag_lat_ms, 95.0),
        grag_lat_ms.iter().sum::<f64>() / m as f64
    );
    println!(
        "latency_delta: +{:.3} ms mean (GraphRAG vs plain RAG)",
        grag_lat_ms.iter().sum::<f64>() / m as f64 - rag_lat_ms.iter().sum::<f64>() / m as f64
    );
    println!();
    println!(
        "--- support recall@{} + latency per expansion hop (golden multi-hop support) ---",
        k
    );
    println!(
        "questions: {} (skipped: {}) | support_size_avg: {:.2} | path edges: {}",
        golden.len(),
        m.saturating_sub(golden.len()),
        mean(&support_sizes),
        edge_kinds
            .iter()
            .map(|(kind, count)| format!("{kind}={count}"))
            .collect::<Vec<_>>()
            .join(" ")
    );
    for run in &hop_runs {
        println!(
            "hops={} : support_recall={:.4} reach={:.4} lat_p50={:.3} ms p95={:.3} ms mean={:.3} ms",
            run.hops, run.recall_at_k, run.recall_reach, run.lat_p50_ms, run.lat_p95_ms, run.lat_mean_ms
        );
    }
    if let (Some(first), Some(last)) = (hop_runs.first(), hop_runs.last()) {
        let per_hop = (last.lat_mean_ms - first.lat_mean_ms) / (last.hops - first.hops) as f64;
        println!("per_hop_delta (0->3): {:.3} ms", per_hop);
    }
    if pins_enforced {
        println!(
            "support_recall pins (asserted): {}",
            SUPPORT_RECALL_PINS
                .iter()
                .map(|(hops, pin)| format!("hops={hops}>={pin:.4}"))
                .collect::<Vec<_>>()
                .join(" ")
        );
        println!(
            "support_reach pins (asserted): {}",
            SUPPORT_REACH_PINS
                .iter()
                .map(|(hops, pin)| format!("hops={hops}>={pin:.4}"))
                .collect::<Vec<_>>()
                .join(" ")
        );
    } else {
        println!(
            "support_recall pins not enforced at this scale (pinned at {PINNED_NODES} nodes / {PINNED_QUERIES} queries)"
        );
    }
    println!();
    println!("--- token reduction (whitespace proxy) ---");
    println!("rag_tokens_avg   : {:.1}", rag_tok_avg);
    println!("graphrag_tokens_avg: {:.1}", grag_tok_avg);
    println!(
        "token_reduction  : {:.3} ({:+.2}%)",
        token_reduction,
        token_reduction * 100.0
    );
    println!();
    println!("--- graph stats ---");
    println!(
        "seeds_found_avg   : {:.2}",
        seeds_found.iter().sum::<usize>() as f64 / m as f64
    );
    println!(
        "nodes_expanded_avg: {:.2}",
        nodes_expanded.iter().sum::<usize>() as f64 / m as f64
    );
    println!(
        "context_edge_sample: {}",
        grag_pipe
            .search(&db, ns, Some(&queries[0].0), Some(&queries[0].1))?
            .edges
            .len()
    );

    // 6. Optional JSON report.
    if let Some(path) = out_path {
        let doc = serde_json::json!({
            "schema_version": 1,
            "generated_by": "benchmarks/graphrag_bench.rs (MKT-16)",
            "generated_at": chrono_now(),
            "hardware": { "os": os, "arch": arch, "cpus": cpus, "cpu_model": cpu_model },
            "corpus": { "nodes": n, "queries": m, "topics": n_topics, "dim": 32, "edges_per_node": edges_per_node },
            "methodology": {
                "db": ":memory:",
                "warmup": 10,
                "token_count": "whitespace-split proxy, not a tokenizer",
                "rag_baseline": "GraphRagPipeline with expansion_hops=0 (seeds only)",
                "graphrag": "GraphRagPipeline with expansion_hops=2",
                "support_recall": "golden support = BFS shortest path seed->target at GOLDEN_MIN_HOPS over the generator's own edges (no external qrels); k = GraphRagPipeline::retrieval_top_k; retrieved = GraphRagResult.nodes ids"
            },
            "results": {
                "index_secs": index_secs,
                "index_nodes_per_sec": n as f64 / index_secs,
                "query_latency_ms": {
                    "rag_p50": percentile(&rag_lat_ms, 50.0),
                    "rag_p95": percentile(&rag_lat_ms, 95.0),
                    "rag_mean": rag_lat_ms.iter().sum::<f64>() / m as f64,
                    "graphrag_p50": percentile(&grag_lat_ms, 50.0),
                    "graphrag_p95": percentile(&grag_lat_ms, 95.0),
                    "graphrag_mean": grag_lat_ms.iter().sum::<f64>() / m as f64
                },
                "per_hop_mean_ms": hop_runs.iter().map(|run| format!("hops={}: {:.3}", run.hops, run.lat_mean_ms)).collect::<Vec<_>>(),
                "support_recall": {
                    "metric": "|retrieved(k) ∩ golden_support| / |golden_support|",
                    "k": k,
                    "k_source": "GraphRagPipeline::retrieval_top_k",
                    "golden_min_hops": GOLDEN_MIN_HOPS,
                    "questions": golden.len(),
                    "skipped": m.saturating_sub(golden.len()),
                    "support_size_avg": mean(&support_sizes),
                    "path_edge_kinds": edge_kinds,
                    "by_hops": hop_runs.iter().map(|run| serde_json::json!({
                        "hops": run.hops,
                        "support_recall": run.recall_at_k,
                        "support_reach": run.recall_reach,
                        "lat_p50_ms": run.lat_p50_ms,
                        "lat_p95_ms": run.lat_p95_ms,
                        "lat_mean_ms": run.lat_mean_ms,
                    })).collect::<Vec<_>>(),
                    "reach_k": max_expansion_nodes,
                    "pins": SUPPORT_RECALL_PINS.iter().map(|(hops, pin)| serde_json::json!({
                        "hops": hops,
                        "min": pin,
                    })).collect::<Vec<_>>(),
                    "reach_pins": SUPPORT_REACH_PINS.iter().map(|(hops, pin)| serde_json::json!({
                        "hops": hops,
                        "min": pin,
                    })).collect::<Vec<_>>(),
                    "pins_enforced": pins_enforced,
                },
                "tokens": {
                    "rag_avg": rag_tok_avg,
                    "graphrag_avg": grag_tok_avg,
                    "token_reduction": token_reduction
                },
                "graph_stats": {
                    "seeds_found_avg": seeds_found.iter().sum::<usize>() as f64 / m as f64,
                    "nodes_expanded_avg": nodes_expanded.iter().sum::<usize>() as f64 / m as f64
                }
            }
        });
        fs::create_dir_all(path.parent().unwrap_or(std::path::Path::new(".")))?;
        fs::write(&path, serde_json::to_string_pretty(&doc)?)?;
        println!("\nwrote JSON report: {}", path.display());
    }

    Ok(())
}

fn chrono_now() -> String {
    // Std-only timestamp (avoids pulling chrono just for a report header).
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let days = now / 86400;
    let secs = now % 86400;
    format!(
        "epoch-{} ({}d {:02}:{:02}:{:02} UTC)",
        now,
        days,
        secs / 3600,
        (secs % 3600) / 60,
        secs % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 5-node line 0→1→2→3 plus a same-topic shortcut 0→4 (topic grid of 4).
    fn tiny_corpus() -> Corpus {
        Corpus {
            ids: (0..5).map(|i| i as u128).collect(),
            contents: (0..5).map(|i| format!("doc {i}")).collect(),
            vectors: vec![vec![0.0; 32]; 5],
            out_edges: vec![
                vec![(4, "hub"), (1, "misc")],
                vec![(2, "misc")],
                vec![(3, "misc")],
                vec![],
                vec![],
            ],
        }
    }

    #[test]
    fn golden_path_is_a_real_path_of_the_requested_depth() {
        let corpus = tiny_corpus();
        let (support, kinds) = golden_path(&corpus, 0, 3, 4).expect("path at depth 3");
        assert_eq!(support, vec![0, 1, 2, 3]);
        assert_eq!(kinds, vec!["misc", "misc", "misc"]);
        for pair in support.windows(2) {
            assert!(
                corpus.out_edges[pair[0]].iter().any(|&(t, _)| t == pair[1]),
                "{} -> {} is not an edge of the generator",
                pair[0],
                pair[1]
            );
        }
    }

    #[test]
    fn golden_path_prefers_a_cross_topic_target_at_the_same_depth() {
        let corpus = tiny_corpus();
        // Depth 1 level is [4, 1] in BFS order; 4 is topic 0 (same as the
        // seed), 1 is topic 1 → the cross-topic node wins despite coming later.
        let (support, kinds) = golden_path(&corpus, 0, 1, 4).expect("path at depth 1");
        assert_eq!(support, vec![0, 1]);
        assert_eq!(kinds, vec!["misc"]);
    }

    #[test]
    fn support_recall_counts_support_hits_over_support_size() {
        let retrieved: HashSet<u128> = [10u128, 20, 99].into();
        let support: HashSet<u128> = [10u128, 20, 30, 40].into();
        assert!((support_recall(&retrieved, &support) - 0.5).abs() < 1e-12);
        assert_eq!(support_recall(&retrieved, &HashSet::new()), 0.0);
    }

    #[test]
    fn pins_fail_when_recall_drops_below_the_measured_value() {
        let pins = [(0, 0.25), (3, 0.75)];
        assert!(check_pins(&[(0, 0.25), (3, 0.75)], &pins).is_ok());
        assert!(check_pins(&[(0, 0.25), (3, 0.80)], &pins).is_ok());
        let err = check_pins(&[(0, 0.25), (3, 0.50)], &pins).expect_err("regression must fail");
        assert!(err.contains("hops=3"), "{err}");
        assert!(
            check_pins(&[(0, 0.25)], &pins).is_err(),
            "a pinned hop that was not measured must fail too"
        );
    }
}
