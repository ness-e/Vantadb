//! FIND-929 — the assembly (`lexical + RRF`) is 46 % of the hybrid query.
//!
//! `FIND-917` left the hybrid query at **1,74 ms** over a 315-key corpus and
//! named the remainder as `0,95` vector leg + `0,80` "lexical + RRF assembly" +
//! `0,04` probe route. This probe splits that `0,80` by moving **one piece at a
//! time** over the same corpus and the same query set, the way `FIND-906` split
//! its own path — and it **accounts**: `sum(pieces)` is printed against the
//! measured total with the residual named, never absorbed.
//!
//! | piece | what is timed | mirrors |
//! |---|---|---|
//! | `hybrid` | the row's query: text + vector + `session_id` filter + `exclude_superseded`, `top_k=10` | `evals/soak_test.py` |
//! | `lex` | the same request with the vector cleared, `top_k = budget` | `lexical_search(ns, text, filters, 40)` |
//! | `vec` | the same request with the text cleared, `top_k = budget` | `vector_memory_search(ns, qv, filters, 40, metric, None)` |
//! | residual | `hybrid - lex - vec` | RRF + page assembly (`run_search_page`) |
//!
//! `lex`/`vec` are the *same function calls with the same arguments* the hybrid
//! arm makes (`budget = hybrid_candidate_budget(10) = 40`), so the subtraction is
//! a subtraction of identical work and not of two different shapes.
//!
//! Two independent axes come with it:
//!   * **how many lists enter fusion** and how big they are — from
//!     `explain_memory_search`, which runs the same legs and reports
//!     `HybridFusionReport { text_candidates, vector_candidates, fused_candidates }`;
//!   * **whether the lexical leg walks the whole namespace for a prefix** — the
//!     budget sweep (`10 / 40 / 80`) tells whether it scales with the *window*
//!     (hydration) or with the *corpus* (scan). Run with `VANTA_TEXT_PROFILE=1`
//!     for the leg's internal stages (`docstats_us`, `scan_us`, `loop_us`,
//!     `postings`), which the lexical arm already prints.
//!
//! Usage
//! -----
//! ```text
//! cargo run --release --example find929_fusion_breakdown -- --turns 300 --queries 40
//! VANTA_TEXT_PROFILE=1 cargo run --release --example find929_fusion_breakdown -- --turns 300
//! cargo run --release --example find929_fusion_breakdown -- --selftest
//! ```
//!
//! `--selftest` needs no store: it pins the accounting arithmetic and the fact
//! that the three variants really are the three routes (a `lex` run that still
//! engaged the vector arm, or a `vec` run that still engaged the text arm, would
//! make the whole subtraction a claim about a path that never ran).

use std::collections::hash_map::DefaultHasher;
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use vantadb::{Config, Embedded, MemoryInput, MemoryMetadata, MemorySearchRequest, Value};

const NAMESPACE: &str = "engineering_agent_memory";
const SESSIONS: [&str; 5] = [
    "session_arch",
    "session_perf",
    "session_sec",
    "session_ui",
    "session_db",
];
const TOPICS: [&str; 5] = [
    "Architecture",
    "Performance",
    "Security",
    "UI Tokens",
    "Database WAL",
];
const COMPONENTS: [&str; 4] = [
    "MemoryCoordinator",
    "PartitionManager",
    "ShreddingStore",
    "HnswGraphIndex",
];
const PATTERNS: [&str; 4] = [
    "FastGate filter",
    "Write-Ahead Log",
    "LSM Compactor",
    "RRF Fusion",
];
/// The row's page size (`evals/soak_test.py` searches `top_k=10`).
const TOP_K: usize = 10;
const DIMS: usize = 384;

// ── accounting ─────────────────────────────────────────────────────────

/// `total = sum(pieces) + residual`, with the residual **named** rather than
/// absorbed into a piece. A split that does not add up is not a split.
struct Account {
    total: f64,
    parts: Vec<(&'static str, f64)>,
}

impl Account {
    fn new(total: f64, parts: Vec<(&'static str, f64)>) -> Self {
        Self { total, parts }
    }

    fn sum(&self) -> f64 {
        self.parts.iter().map(|(_, v)| *v).sum()
    }

    fn residual(&self) -> f64 {
        self.total - self.sum()
    }

    fn pct(&self, value: f64) -> f64 {
        if self.total.abs() <= f64::EPSILON {
            0.0
        } else {
            value / self.total * 100.0
        }
    }
}

// ── sampling ───────────────────────────────────────────────────────────

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn p50(mut v: Vec<f64>) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    v[(v.len() - 1) / 2]
}

fn p95(mut v: Vec<f64>) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    let rank = ((v.len() as f64) * 0.95).ceil() as usize;
    v[rank.saturating_sub(1).min(v.len() - 1)]
}

fn time<T>(f: impl FnOnce() -> T) -> (T, f64) {
    let t = Instant::now();
    let out = f();
    (out, ms(t.elapsed()))
}

// ── corpus (the soak shape, deterministic) ─────────────────────────────

/// Deterministic unit vector: `DefaultHasher` (fixed keys) seeds a splitmix64,
/// so the same text always yields the same 384d vector across runs and hosts.
fn vector_for(seed_text: &str) -> Vec<f32> {
    let mut hasher = DefaultHasher::new();
    seed_text.hash(&mut hasher);
    let mut state = hasher.finish();
    let mut out = Vec::with_capacity(DIMS);
    let mut sum_sq = 0.0f64;
    for _ in 0..DIMS {
        // splitmix64
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        // map to (-1, 1)
        let value = (z as f64 / u64::MAX as f64) * 2.0 - 1.0;
        sum_sq += value * value;
        out.push(value as f32);
    }
    let norm = sum_sq.sqrt() as f32;
    for value in &mut out {
        *value /= norm;
    }
    out
}

fn metadata_for(session: &str, turn: usize) -> MemoryMetadata {
    let mut meta = MemoryMetadata::new();
    meta.insert("session_id".into(), Value::String(session.into()));
    meta.insert("turn".into(), Value::Int(turn as i64));
    meta.insert(
        "topic".into(),
        Value::String(TOPICS[(turn - 1) % TOPICS.len()].into()),
    );
    meta.insert("layer".into(), Value::String("L1".into()));
    meta.insert("lead".into(), Value::String("Alice".into()));
    meta
}

fn input(namespace: &str, key: String, payload: &str, session: &str, turn: usize) -> MemoryInput {
    MemoryInput {
        namespace: namespace.into(),
        key,
        payload: payload.into(),
        metadata: metadata_for(session, turn),
        vector: Some(vector_for(payload)),
        sparse_vector: None,
        ttl_ms: None,
        ..Default::default()
    }
}

/// Fill the store with `turns` fact records plus one preference record every 20
/// turns, superseding the previous one — the `evals/soak_test.py` shape, which
/// is what makes the namespace 315 keys at 300 turns.
fn fill(db: &Embedded, turns: usize) -> Result<usize, String> {
    let mut latest_pref: BTreeMap<String, String> = BTreeMap::new();
    for turn in 1..=turns {
        let sid = SESSIONS[(turn - 1) % SESSIONS.len()];
        let text = format!(
            "[{sid} t={turn}] {} changes {} parameter to {}",
            COMPONENTS[turn % COMPONENTS.len()],
            PATTERNS[turn % PATTERNS.len()],
            16 + (turn % 8192)
        );
        db.put(input(
            NAMESPACE,
            format!("ep_{sid}_t{turn:04}"),
            &text,
            sid,
            turn,
        ))
        .map_err(|e| e.to_string())?;

        if turn % 20 == 0 {
            let key = format!("pref_{sid}_t{turn:04}");
            let payload = format!(
                "[{sid} Preference] rollout window set to {} at turn {turn}",
                8 + turn % 64
            );
            db.put(input(NAMESPACE, key.clone(), &payload, sid, turn))
                .map_err(|e| e.to_string())?;
            if let Some(previous) = latest_pref.insert(sid.to_string(), key.clone()) {
                db.supersede(NAMESPACE, &previous, &key)
                    .map_err(|e| e.to_string())?;
            }
        }
    }
    db.flush().map_err(|e| e.to_string())?;
    db.count(NAMESPACE, None)
        .map(|n| n as usize)
        .map_err(|e| e.to_string())
}

/// The row's query text and vector for query index `qi`.
fn query_for(qi: usize) -> (String, Vec<f32>) {
    let text = format!(
        "{} {}",
        COMPONENTS[qi % COMPONENTS.len()],
        PATTERNS[qi % PATTERNS.len()]
    );
    let vector = vector_for(&format!("{}:{text}", TOPICS[0]));
    (text, vector)
}

// ── requests ───────────────────────────────────────────────────────────

fn hybrid_request(text: &str, vector: &[f32], session: &str, top_k: usize) -> MemorySearchRequest {
    MemorySearchRequest {
        namespace: NAMESPACE.into(),
        query_vector: vector.to_vec(),
        text_query: Some(text.into()),
        filters: session_filter(session),
        top_k,
        exclude_superseded: true,
        ..Default::default()
    }
}

fn session_filter(session: &str) -> MemoryMetadata {
    let mut filters = MemoryMetadata::new();
    filters.insert("session_id".into(), Value::String(session.into()));
    filters
}

fn lexical_request(text: &str, session: &str, top_k: usize) -> MemorySearchRequest {
    MemorySearchRequest {
        namespace: NAMESPACE.into(),
        query_vector: Vec::new(),
        text_query: Some(text.into()),
        filters: session_filter(session),
        top_k,
        exclude_superseded: true,
        ..Default::default()
    }
}

fn vector_request(vector: &[f32], session: &str, top_k: usize) -> MemorySearchRequest {
    MemorySearchRequest {
        namespace: NAMESPACE.into(),
        query_vector: vector.to_vec(),
        text_query: None,
        filters: session_filter(session),
        top_k,
        exclude_superseded: true,
        ..Default::default()
    }
}

/// The lexical leg with a filter that matches every record in the corpus
/// (`layer = "L1"`), at the same window. Control for the window-starvation
/// mechanism: same route, same corpus, same `limit` — only the selectivity of the
/// filter inside `select_ranked_candidates::keep` changes.
fn lexical_layer_request(text: &str, top_k: usize) -> MemorySearchRequest {
    let mut filters = MemoryMetadata::new();
    filters.insert("layer".into(), Value::String("L1".into()));
    MemorySearchRequest {
        namespace: NAMESPACE.into(),
        query_vector: Vec::new(),
        text_query: Some(text.into()),
        filters,
        top_k,
        exclude_superseded: true,
        ..Default::default()
    }
}

/// Budget the hybrid arm actually hands each leg (`hybrid_candidate_budget`,
/// `sdk/search/fusion.rs` — crate-internal, so the probe replicates its body from
/// the public constants and `--selftest` pins the value the hybrid arm really uses).
fn budget_for(top_k: usize) -> usize {
    use vantadb::search_profile::{
        CANDIDATE_MULTIPLIER, MAX_CANDIDATE_BUDGET, MIN_CANDIDATE_BUDGET,
    };
    top_k
        .saturating_mul(CANDIDATE_MULTIPLIER)
        .clamp(MIN_CANDIDATE_BUDGET, MAX_CANDIDATE_BUDGET)
        .max(top_k)
}

// ── measure ────────────────────────────────────────────────────────────

struct Row {
    hybrid: f64,
    hybrid_p95: f64,
    lex40: f64,
    vec40: f64,
    lex10: f64,
    vec10: f64,
    lex80: f64,
    vec80: f64,
    /// The lexical leg at the same window, with a filter that matches **every**
    /// record (`layer=L1`). Same route, same window, same corpus — the only
    /// difference is that the window can be filled on the first batch. If the
    /// leg is dearer with the selective filter, the driver is the hydration
    /// walking the whole matching set because the page never fills.
    lex_layer40: f64,
    /// Hits each lexical run returned (the page the fusion actually saw).
    lex40_hits: usize,
    lex_layer40_hits: usize,
}

fn warm(db: &Embedded, session: &str, budget: usize) -> Result<(), String> {
    let (text, vector) = query_for(0);
    for _ in 0..3 {
        db.search(hybrid_request(&text, &vector, session, TOP_K))
            .map_err(|e| e.to_string())?;
        db.search(lexical_request(&text, session, budget))
            .map_err(|e| e.to_string())?;
        db.search(vector_request(&vector, session, budget))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// One interleaved block over the query set. Returns per-piece p50s.
fn block(db: &Embedded, queries: usize) -> Result<Vec<Vec<f64>>, String> {
    let session = SESSIONS[0];
    let budget = budget_for(TOP_K);
    let mut hybrid = Vec::new();
    let mut lex40 = Vec::new();
    let mut vec40 = Vec::new();
    let mut lex10 = Vec::new();
    let mut vec10 = Vec::new();
    let mut lex80 = Vec::new();
    let mut vec80 = Vec::new();
    let mut lex_layer40 = Vec::new();

    for qi in 0..queries {
        let (text, vector) = query_for(qi);
        // Interleaved so a machine that drifts drifts for every piece alike.
        let (hits, h) = time(|| db.search(hybrid_request(&text, &vector, session, TOP_K)));
        hits.map_err(|e| e.to_string())?;
        hybrid.push(h);

        let (hits, l) = time(|| db.search(lexical_request(&text, session, budget)));
        hits.map_err(|e| e.to_string())?;
        lex40.push(l);

        let (hits, v) = time(|| db.search(vector_request(&vector, session, budget)));
        hits.map_err(|e| e.to_string())?;
        vec40.push(v);

        let (hits, l) = time(|| db.search(lexical_request(&text, session, TOP_K)));
        hits.map_err(|e| e.to_string())?;
        lex10.push(l);

        let (hits, v) = time(|| db.search(vector_request(&vector, session, TOP_K)));
        hits.map_err(|e| e.to_string())?;
        vec10.push(v);

        let (hits, l) = time(|| db.search(lexical_request(&text, session, budget * 2)));
        hits.map_err(|e| e.to_string())?;
        lex80.push(l);

        let (hits, v) = time(|| db.search(vector_request(&vector, session, budget * 2)));
        hits.map_err(|e| e.to_string())?;
        vec80.push(v);

        let (hits, l) = time(|| db.search(lexical_layer_request(&text, budget)));
        hits.map_err(|e| e.to_string())?;
        lex_layer40.push(l);
    }

    Ok(vec![
        hybrid,
        lex40,
        vec40,
        lex10,
        vec10,
        lex80,
        vec80,
        lex_layer40,
    ])
}

fn measure(db: &Embedded, queries: usize, repeats: usize) -> Result<Row, String> {
    let session = SESSIONS[0];
    let budget = budget_for(TOP_K);
    warm(db, session, budget)?;

    // Blocks repeat the whole interleaved sweep; the reported number is the
    // MEDIAN OF THE BLOCK p50s, so one noisy block cannot become the finding.
    let mut blocks = Vec::new();
    for _ in 0..repeats {
        blocks.push(block(db, queries)?);
    }
    let column =
        |index: usize| -> f64 { p50(blocks.iter().map(|b| p50(b[index].clone())).collect()) };
    let spread = |index: usize| -> (f64, f64) {
        let mut v: Vec<f64> = blocks.iter().map(|b| p50(b[index].clone())).collect();
        v.sort_by(|a, b| a.total_cmp(b));
        (v[0], v[v.len() - 1])
    };
    for (name, index) in [
        ("hybrid", 0),
        ("lexical", 1),
        ("vector", 2),
        ("lexical layer-only", 7),
    ] {
        let (low, high) = spread(index);
        if high > low * 3.0 && low > 0.05 {
            println!(
                "WARN {name} block p50 spread {low:.3} .. {high:.3} ms (x{:.1}) - treat as a range, not a point",
                high / low
            );
        }
    }

    // Hits actually returned: a leg that returns 15 of a 40 window is a leg whose
    // window never filled, which is what makes the hydration walk the posting set.
    let (text, _) = query_for(0);
    let lex40_hits = db
        .search(lexical_request(&text, session, budget))
        .map_err(|e| e.to_string())?
        .len();
    let lex_layer40_hits = db
        .search(lexical_layer_request(&text, budget))
        .map_err(|e| e.to_string())?
        .len();

    Ok(Row {
        hybrid: column(0),
        hybrid_p95: p95(blocks[0][0].clone()),
        lex40: column(1),
        vec40: column(2),
        lex10: column(3),
        vec10: column(4),
        lex80: column(5),
        vec80: column(6),
        lex_layer40: column(7),
        lex40_hits,
        lex_layer40_hits,
    })
}

/// What the fusion sees: one `explain_memory_search` run, which executes the same
/// two legs and reports the candidate counts. Without it, "how many lists enter
/// the RRF" would be an inference from the code instead of a reported number.
fn fusion_counts(db: &Embedded) -> Result<(usize, usize, usize, f32, usize), String> {
    let session = SESSIONS[0];
    let (text, vector) = query_for(0);
    let request = hybrid_request(&text, &vector, session, TOP_K);
    let explanation = db
        .explain_memory_search(request.clone())
        .map_err(|e| e.to_string())?;
    let report = explanation
        .fusion_report
        .ok_or_else(|| "hybrid explain returned no fusion report".to_string())?;
    let hits = db.search(request.clone()).map_err(|e| e.to_string())?;
    Ok((
        report.text_candidates,
        report.vector_candidates,
        report.fused_candidates,
        report.rrf_k as f32,
        hits.len(),
    ))
}

/// Canonical hash of the returned `(key, score)` pairs over the query set: the
/// probe's own ordering observable, so a change that moves a tie is caught by
/// this probe and not only by the Python equivalence probe.
fn ranking_digest(db: &Embedded, queries: usize) -> Result<String, String> {
    let session = SESSIONS[0];
    let mut hasher = DefaultHasher::new();
    for qi in 0..queries {
        let (text, vector) = query_for(qi);
        let hits = db
            .search(hybrid_request(&text, &vector, session, TOP_K))
            .map_err(|e| e.to_string())?;
        for hit in hits {
            hit.record.key.hash(&mut hasher);
            hit.score.to_bits().hash(&mut hasher);
        }
    }
    Ok(format!("{:016x}", hasher.finish()))
}

fn run(turns: usize, queries: usize, repeats: usize, store: &str) -> Result<(), String> {
    let path = PathBuf::from(store);
    let on_disk = path.to_string_lossy() != ":memory:";
    if on_disk {
        let _ = std::fs::remove_dir_all(&path);
    }
    let (db, open_ms) = time(|| {
        Embedded::open_with_config(Config {
            storage_path: path.to_string_lossy().to_string(),
            ..Default::default()
        })
    });
    let db = db.map_err(|e| format!("open {}: {e}", path.display()))?;

    let (fill_result, fill_ms) = time(|| fill(&db, turns));
    let live_keys = fill_result?;

    let (counts, counts_ms) = time(|| fusion_counts(&db));
    let (text_candidates, vector_candidates, fused_candidates, rrf_k, page_len) = counts?;

    let (rows, rows_ms) = time(|| measure(&db, queries, repeats));
    let rows = rows?;

    let digest = ranking_digest(&db, queries)?;

    println!("== FIND-929 fusion breakdown ==");
    println!("store      {}", path.display());
    println!(
        "corpus     {turns} turns -> {live_keys} keys ({} sessions, {DIMS}d, supersede every 20) · open {open_ms:.1} ms · fill {fill_ms:.1} ms",
        SESSIONS.len()
    );
    println!(
        "fusion     {text_candidates} lexical + {vector_candidates} vector candidates -> {fused_candidates} fused (rrf_k {rrf_k}) · page {page_len} hits"
    );
    println!(
        "queries    {queries} · measurement window {rows_ms:.1} ms · explain {counts_ms:.1} ms\n"
    );

    let budget = budget_for(TOP_K);
    println!("piece                         p50 ms    p95 ms   what it is");
    println!(
        "hybrid (top_k={TOP_K})            {:>7.3}   {:>7.3}   the row's query: both arms + fusion + page",
        rows.hybrid, rows.hybrid_p95
    );
    println!(
        "lexical leg (budget={budget})       {:>7.3}         -   lexical_search(ns, text, filters, {budget}) · {} hits of {budget}",
        rows.lex40, rows.lex40_hits
    );
    println!(
        "vector leg  (budget={budget})       {:>7.3}         -   vector_memory_search(ns, qv, filters, {budget})",
        rows.vec40
    );

    // ── accounting: the sum must be able to fail ──
    let acct = Account::new(
        rows.hybrid,
        vec![("lexical leg", rows.lex40), ("vector leg", rows.vec40)],
    );
    println!("\n== accounting (p50) ==");
    println!("hybrid            {:>8.3} ms", acct.total);
    for (name, value) in &acct.parts {
        println!(
            "  {name:<16} {:>8.3} ms  {:>5.1} %",
            value,
            acct.pct(*value)
        );
    }
    println!(
        "  {:<16} {:>8.3} ms  {:>5.1} %",
        "sum of legs",
        acct.sum(),
        acct.pct(acct.sum())
    );
    println!(
        "  {:<16} {:>8.3} ms  {:>5.1} %   <- RRF + page assembly (run_search_page)",
        "residual",
        acct.residual(),
        acct.pct(acct.residual())
    );
    let per_candidate_us = if fused_candidates > 0 {
        acct.residual() * 1000.0 / fused_candidates as f64
    } else {
        0.0
    };
    println!(
        "  residual per fused candidate: {per_candidate_us:.3} us ({} candidates)",
        fused_candidates
    );

    // ── the budget sweep: window-driven (hydration) or corpus-driven (scan)? ──
    println!("\n== budget sweep (same corpus, same filters) ==");
    println!("window    lexical p50 ms   vector p50 ms");
    for (window, lex, vec) in [
        (TOP_K, rows.lex10, rows.vec10),
        (budget, rows.lex40, rows.vec40),
        (budget * 2, rows.lex80, rows.vec80),
    ] {
        println!("{window:<9} {lex:>14.3}   {vec:>13.3}");
    }
    println!(
        "lexical {TOP_K}->{} window: x{:.2} · vector {TOP_K}->{}: x{:.2}",
        budget * 2,
        if rows.lex10 > 0.0 {
            rows.lex80 / rows.lex10
        } else {
            0.0
        },
        budget * 2,
        if rows.vec10 > 0.0 {
            rows.vec80 / rows.vec10
        } else {
            0.0
        }
    );

    // ── the mechanism: does the selective filter starve the window? ──
    println!("\n== window starvation (same corpus, same window={budget}, same route) ==");
    println!(
        "session_id filter   {:>7.3} ms · {:>2} hits of {budget}   <- the row's filter",
        rows.lex40, rows.lex40_hits
    );
    println!(
        "layer=L1 filter     {:>7.3} ms · {:>2} hits of {budget}   <- every record matches",
        rows.lex_layer40, rows.lex_layer40_hits
    );
    let starve_ratio = if rows.lex_layer40 > 0.0 {
        rows.lex40 / rows.lex_layer40
    } else {
        0.0
    };
    println!(
        "selective filter costs x{starve_ratio:.2} the permissive one at the same window\n\
         (the leg hydrates until the window fills; a filter that matches 1 in 4 keeps walking)"
    );

    println!("\nranking digest (key, score over {queries} queries): {digest}");
    println!("note: VANTA_TEXT_PROFILE=1 prints the lexical leg's internal stages on stderr");

    if on_disk {
        let _ = std::fs::remove_dir_all(&path);
    }
    Ok(())
}

// ── selftest ───────────────────────────────────────────────────────────

fn selftest() -> Result<(), String> {
    // 1. The accounting must be able to report a residual, and must not hide one.
    let a = Account::new(100.0, vec![("x", 30.0), ("y", 50.0)]);
    assert!((a.sum() - 80.0).abs() < 1e-9, "sum: {}", a.sum());
    assert!(
        (a.residual() - 20.0).abs() < 1e-9,
        "residual: {}",
        a.residual()
    );
    assert!((a.pct(30.0) - 30.0).abs() < 1e-9);
    assert_eq!(Account::new(0.0, vec![("x", 0.0)]).pct(0.0), 0.0);
    // A residual may be negative (the legs measurably exceed the total): that is
    // a finding, not a reason to take an absolute value.
    assert!(Account::new(10.0, vec![("x", 12.0)]).residual() < 0.0);
    assert_eq!(p50(vec![5.0, 1.0, 3.0]), 3.0);
    assert_eq!(p95(vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0]), 7.0);

    // 2. The budget the probe uses is the one the hybrid arm hands the legs.
    assert_eq!(budget_for(TOP_K), 40, "hybrid_candidate_budget(10) == 40");

    // 3. The three variants must be the three routes, or the subtraction is a
    //    claim about paths that never ran.
    let db = Embedded::open_with_config(Config {
        storage_path: ":memory:".into(),
        backend_kind: vantadb::BackendKind::InMemory,
        ..Default::default()
    })
    .map_err(|e| e.to_string())?;
    fill(&db, 40)?;
    let (text, vector) = query_for(0);
    let session = SESSIONS[0];

    let explained_hybrid = db
        .explain_memory_search(hybrid_request(&text, &vector, session, TOP_K))
        .map_err(|e| e.to_string())?;
    assert_eq!(
        explained_hybrid.route, "hybrid",
        "hybrid variant must fuse two arms"
    );
    let report = explained_hybrid
        .fusion_report
        .ok_or_else(|| "hybrid explain must carry a fusion report".to_string())?;
    assert!(
        report.text_candidates > 0,
        "the lexical arm must return candidates"
    );
    assert!(
        report.vector_candidates > 0,
        "the vector arm must return candidates"
    );

    let explained_lex = db
        .explain_memory_search(lexical_request(&text, session, budget_for(TOP_K)))
        .map_err(|e| e.to_string())?;
    assert_eq!(
        explained_lex.route, "text-only",
        "the `lex` variant must not run the vector arm"
    );
    assert!(
        explained_lex.fusion_report.is_none(),
        "text-only must not report a fusion"
    );

    let explained_vec = db
        .explain_memory_search(vector_request(&vector, session, budget_for(TOP_K)))
        .map_err(|e| e.to_string())?;
    assert_eq!(
        explained_vec.route, "vector-only",
        "the `vec` variant must not run the text arm"
    );

    // 4. Determinism: the corpus generator and the ranking must repeat.
    let first = ranking_digest(&db, 4)?;
    let second = ranking_digest(&db, 4)?;
    assert_eq!(first, second, "same corpus + same queries -> same ranking");
    assert_eq!(
        vector_for("alpha"),
        vector_for("alpha"),
        "the vector generator must be deterministic"
    );

    println!("selftest OK");
    Ok(())
}

// ── FIND-936: distinct-query traffic ───────────────────────────────────

/// `FIND-936`: the reuse a read-through volatile cache could actually serve.
///
/// `block()` repeats the same 4 query texts ~120 times (windows 10/40/80 × three
/// blocks), so **any** repetition measured on it is the harness's own loop, not
/// traffic. This mode asks 80 **distinct** `(session, component, pattern)`
/// queries once each — the production shape (one lexical leg per query, the same
/// `budget` the hybrid arm hands it) — and reports the leg's p50 plus the
/// `REUSEPROF` counters, whose `reuse / hydrated` is the ceiling a read-through
/// fill could hit.
///
/// `--no-fill` (`FIND-937`): query a store that **already exists** instead of
/// building one. The fill runs `put`, and the write path (plus the text-index
/// warm) leaves the volatile cache holding the corpus, so every leg of a
/// build-and-query run is a **cache hit** — `payload_us` is identically 0 and
/// the decode path the probe is meant to describe is never reached. Measuring
/// the cold read means querying in a **separate process** on a store built by
/// an earlier one; that is what this mode does.
fn distinct_traffic(turns: usize, store: &str, refill: bool, keep: bool) -> Result<(), String> {
    let path = PathBuf::from(store);
    let on_disk = path.to_string_lossy() != ":memory:";
    if on_disk && refill {
        let _ = std::fs::remove_dir_all(&path);
    }
    let db = Embedded::open_with_config(Config {
        storage_path: path.to_string_lossy().to_string(),
        ..Default::default()
    })
    .map_err(|e| format!("open {}: {e}", path.display()))?;
    let live_keys = if refill {
        fill(&db, turns)?
    } else {
        // `FIND-937`: **do not count here.** `count` hydrates every record it
        // walks, and FIND-936's read-through fill then caches them, so the
        // "cold" process would arrive at its first query with a warm cache —
        // measuring nothing. The corpus size belongs to the fill run.
        0
    };
    let budget = budget_for(TOP_K);

    let mut latencies = Vec::new();
    let mut returned = 0usize;
    // 5 sessions x 4 components x 4 patterns, each exactly once.
    for session in SESSIONS {
        for component in COMPONENTS {
            for pattern in PATTERNS {
                let text = format!("{component} {pattern}");
                let (hits, ms) = time(|| db.search(lexical_request(&text, session, budget)));
                returned += hits.map_err(|e| e.to_string())?.len();
                latencies.push(ms);
            }
        }
    }
    let asked = latencies.len();
    let total: f64 = latencies.iter().sum();
    println!("== FIND-936 distinct-query traffic ==");
    println!("store     {}", path.display());
    println!("corpus    {turns} turns -> {live_keys} keys");
    println!(
        "queries   {asked} distinct (session, component, pattern) · one lexical leg each at budget={budget} · {returned} hits total"
    );
    println!(
        "lexical   p50 {:.3} ms · p95 {:.3} ms · mean {:.3} ms",
        p50(latencies.clone()),
        p95(latencies.clone()),
        total / asked as f64
    );
    println!(
        "note: VANTA_TEXT_PROFILE=1 prints REUSEPROF (reuse / hydrated = the read-through ceiling) per leg"
    );

    if on_disk && refill && !keep {
        let _ = std::fs::remove_dir_all(&path);
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let flag = |name: &str| args.iter().any(|a| a == name);

    let value = |name: &str, default: &str| -> String {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
            .unwrap_or_else(|| default.to_string())
    };

    if flag("--selftest") {
        if let Err(e) = selftest() {
            eprintln!("selftest FAILED: {e}");
            std::process::exit(1);
        }
        return;
    }

    let turns: usize = value("--turns", "300").parse().unwrap_or(300);
    let queries: usize = value("--queries", "40").parse().unwrap_or(40);
    let repeats: usize = value("--repeats", "3").parse().unwrap_or(3);
    let store = value("--store", "");
    let store = if store.is_empty() {
        std::env::temp_dir()
            .join("find929_probe")
            .to_string_lossy()
            .to_string()
    } else {
        store
    };

    if flag("--distinct") {
        if let Err(e) = distinct_traffic(turns, &store, !flag("--no-fill"), flag("--keep")) {
            eprintln!("distinct probe FAILED: {e}");
            std::process::exit(1);
        }
        return;
    }

    if let Err(e) = run(turns, queries, repeats, &store) {
        eprintln!("probe FAILED: {e}");
        std::process::exit(1);
    }
}
