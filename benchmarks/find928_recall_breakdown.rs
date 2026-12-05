//! FIND-928 — the breakdown of `memory_recall`: which piece eats the seconds?
//!
//! The row measured `memory_recall` at p50 6.69 s / p95 22.79 s / max 23.61 s
//! against `memory_search` at 11 ms over the same store, and asked for the
//! split. This probe measures it by moving **one piece at a time** over the
//! same store, the same way FIND-906 split its own path:
//!
//! | piece | what is timed | mirrors |
//! |---|---|---|
//! | gate | `get_embedding_provider()` + `is_synthetic()` | `tools.rs:5315-5329` (`query_embed_hook`) |
//! | embed | `provider.embed_query(q)` | the hook body, `tools.rs:5324` |
//! | persona | `read_scoped_persona` + `get_persona` | `auto_recall.rs:524-557` |
//! | scenes | `list_scenes` + `generate_scene_navigation` | `auto_recall.rs:560-571` |
//! | l1 read | namespaces + session records + `l1/*` scan + ADR lists | `auto_recall.rs:470-515` |
//! | full | `perform_auto_recall_governed` with the handler's exact config | `tools.rs:2414-2451` |
//!
//! It then **accounts**: `sum(pieces)` against `full`, with the residual printed
//! even when it is large. A split that does not add up is not a split.
//!
//! Three variants neutralise one piece each, as an independent cross-check of
//! the direct timings: `no-embed` (hook `None`), `no-l1` (empty `user_text`,
//! which the hook skips by contract), `no-persona-scenes` (an ACL that allows
//! only `l1/`). The deltas of those runs must agree with the direct rows; when
//! they do not, the probe says so instead of picking the prettier number.
//!
//! Usage
//! -----
//! ```text
//! cargo run -p vantadb-mcp --features embed-local --release \
//!   --example find928_recall_breakdown -- --store <dir> [--runs 7] [--query ...]
//! cargo run -p vantadb-mcp --features embed-local --release \
//!   --example find928_recall_breakdown -- --store <dir> --only gate|full
//! cargo run -p vantadb-mcp --features embed-local --example find928_recall_breakdown -- --selftest
//! ```
//!
//! `--only gate` and `--only full` exist because a cold cost can only be
//! measured once per process: the matrix run warms the provider with its own
//! cold total, so the split of that total comes from a second, fresh process.
//!
//! `--selftest` needs no store and no model: it pins the accounting arithmetic,
//! the census filter and the fact that a supplied hook actually engages the
//! vector arm (otherwise "embedding costs X" would be a claim about a path that
//! never ran).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use vanta_memory::core::abstractions::{MemoryRecord, MemoryType};
use vanta_memory::core::hooks::{
    perform_auto_recall_governed, AutoRecallParams, InjectionPolicy, RecallConfig, RecallMode,
    RecallResult, RecallScope,
};
use vanta_memory::core::persona::persona_generator::get_persona;
use vanta_memory::core::profile::profile_sync::{read_scoped_persona, ProfileIsolation};
use vanta_memory::core::record::l1_reader::{
    l1_namespace, read_active_namespace_records, read_active_session_records, sdk_to_memory_record,
};
use vanta_memory::core::record::EmbedFn;
use vanta_memory::core::scene::scene_index::list_scenes;
use vanta_memory::core::scene::scene_navigation::generate_scene_navigation;
use vantadb::sdk::Embedded;

/// The handler's constants (`vantadb-mcp/src/handlers/tools.rs`): the probe
/// must replicate them or it measures a recall nobody calls.
const HANDLER_SESSION_KEY: &str = "mcp";
const HANDLER_TOP_K: usize = 5;
/// `McpConfig::default().byte_budget` = 40 * 1024 (`vantadb-mcp/src/config.rs:170`).
const HANDLER_BUDGET_CHARS: usize = 40 * 1024;
const DEFAULT_QUERY: &str = "find928 breakdown: cuanto pesa el sobre del recall";

// ── accounting ─────────────────────────────────────────────────────────

/// `full = sum(pieces) + residual`, with the residual named rather than
/// absorbed into a piece.
struct Account {
    total: f64,
    sum: f64,
    residual: f64,
    parts: Vec<(&'static str, f64)>,
}

impl Account {
    fn new(total: f64, parts: Vec<(&'static str, f64)>) -> Self {
        let sum: f64 = parts.iter().map(|(_, v)| *v).sum();
        Self {
            total,
            sum,
            residual: total - sum,
            parts,
        }
    }

    fn pct(&self, value: f64) -> f64 {
        if self.total <= 0.0 {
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

/// Nearest-rank p95 (no interpolation: with n≈7 an interpolated p95 is a
/// number nobody measured).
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

// ── the handler's hook, replicated ─────────────────────────────────────

/// Verbatim copy of `query_embed_hook` (`vantadb-mcp/src/handlers/tools.rs:5315`).
/// It is private there and the probe must not touch that crate's code, so the
/// copy is the instrument — and the `--selftest` pins that it engages the
/// vector arm.
fn query_embed_hook() -> Option<EmbedFn> {
    if vantadb::llm::get_embedding_provider().is_synthetic() {
        return None;
    }
    Some(Arc::new(move |q: &str| {
        let provider = vantadb::llm::get_embedding_provider();
        if provider.is_synthetic() {
            return None;
        }
        match provider.embed_query(q) {
            Ok(v) if !v.is_empty() && v.iter().any(|&x| x != 0.0) => Some(v),
            _ => None,
        }
    }))
}

/// Verbatim copy of the handler's `RecallConfig` (`tools.rs:2414-2425`).
fn handler_config() -> RecallConfig {
    RecallConfig {
        mode: RecallMode::Hybrid,
        scope: RecallScope::Agent,
        max_results: HANDLER_TOP_K,
        min_overlap: 1,
        max_chars_per_memory: Some(HANDLER_BUDGET_CHARS),
        max_total_recall_chars: Some(HANDLER_BUDGET_CHARS),
        core_search: false,
        // FIND-286: the handler passes no opt-in filters (defaults).
        ..RecallConfig::default()
    }
}

fn params<'a>(query: &'a str, config: RecallConfig) -> AutoRecallParams<'a> {
    AutoRecallParams {
        user_text: query,
        session_key: HANDLER_SESSION_KEY,
        isolation: Some(ProfileIsolation::default()),
        config,
    }
}

// ── pieces ─────────────────────────────────────────────────────────────

/// Mirrors `auto_recall.rs:470-515`: the current session's records, the
/// cross-session `l1/*` scan, and the three ADR/convention namespaces.
/// Returns `(records_read, namespaces_scanned, records_with_a_usable_vector)` —
/// the last one is what decides whether the paid embedding can rank anything at
/// all (`semantic_ran` needs a non-empty vector pool, `auto_recall.rs:801`).
fn read_l1_pool(db: &Embedded) -> Result<(usize, usize, usize), String> {
    let mut records: Vec<MemoryRecord> = Vec::new();
    let mut namespaces = 0usize;

    records
        .extend(read_active_session_records(db, HANDLER_SESSION_KEY).map_err(|e| e.to_string())?);
    namespaces += 1;

    let current = l1_namespace(HANDLER_SESSION_KEY);
    let all = db.list_namespaces().map_err(|e| e.to_string())?;
    for ns in all.iter().filter(|n| n.starts_with("l1/")) {
        namespaces += 1;
        if *ns == current {
            continue;
        }
        records.extend(read_active_namespace_records(db, ns).map_err(|e| e.to_string())?);
    }

    for adr_ns in ["adr", "conventions", "architecture"] {
        namespaces += 1;
        if let Ok(page) = db.list(
            adr_ns,
            vantadb::sdk::MemoryListOptions {
                exclude_superseded: true,
                ..Default::default()
            },
        ) {
            for item in page.records {
                records.push(sdk_to_memory_record(item));
            }
        }
    }
    let with_vector = records
        .iter()
        .filter(|r| {
            r.vector
                .as_ref()
                .is_some_and(|v| !v.is_empty() && v.iter().any(|&x| x != 0.0))
        })
        .count();
    Ok((records.len(), namespaces, with_vector))
}

fn read_persona(db: &Embedded) -> Result<bool, String> {
    let isolation = ProfileIsolation::default();
    if read_scoped_persona(db, &isolation)
        .map_err(|e| e.to_string())?
        .is_some()
    {
        return Ok(true);
    }
    Ok(get_persona(db, HANDLER_SESSION_KEY)
        .map_err(|e| e.to_string())?
        .is_some())
}

fn read_scenes(db: &Embedded) -> Result<usize, String> {
    let entries = list_scenes(db, HANDLER_SESSION_KEY).map_err(|e| e.to_string())?;
    let _nav = generate_scene_navigation(&entries);
    Ok(entries.len())
}

// ── measure ────────────────────────────────────────────────────────────

/// `Ok(None)` is a legitimate outcome ("nothing to inject, nothing denied") —
/// the handler branches on it (`tools.rs:2501`), so the probe must too instead
/// of failing a run that the product considers a success.
fn run_full(
    db: &Embedded,
    query: &str,
    hook: Option<&EmbedFn>,
    policy: &InjectionPolicy,
) -> Result<Option<RecallResult>, String> {
    perform_auto_recall_governed(db, params(query, handler_config()), hook, policy)
        .map_err(|e| e.to_string())
}

/// Wrap a hook so every invocation is counted. On the recall path one call is
/// one provider construction, so the count is exactly what the FIND-928 guard
/// has to keep at zero.
fn counting_hook(inner: EmbedFn, calls: Arc<AtomicUsize>) -> EmbedFn {
    Arc::new(move |q: &str| {
        calls.fetch_add(1, Ordering::SeqCst);
        inner(q)
    })
}

/// A hook that costs what a cold provider construction costs (measured: 1.9 s).
/// Used as the instrument for the guard: if the guard regresses, the recall
/// jumps by this much and the run cannot hide it.
fn expensive_hook() -> EmbedFn {
    Arc::new(|_| {
        std::thread::sleep(Duration::from_millis(1900));
        Some(vec![0.1f32; 384])
    })
}

fn measure(store: &str, query: &str, runs: usize) -> Result<(), String> {
    println!("== FIND-928 recall breakdown ==");
    println!("store      {store}");
    println!("query      {query:?}");
    println!("runs       {runs}\n");

    let (db, open_ms) = time(|| Embedded::open(store));
    let db = db.map_err(|e| format!("open {store}: {e}"))?;

    // ── census: what the recall actually scans ──
    let (census, census_ms) = time(|| read_l1_pool(&db));
    let (records, namespaces, with_vector) = census?;
    let all_ns = db.list_namespaces().map_err(|e| e.to_string())?;
    println!(
        "census     {} namespaces ({} l1/*) · {records} records in the recall pool · {with_vector} with a usable vector · {census_ms:.1} ms",
        all_ns.len(),
        all_ns.iter().filter(|n| n.starts_with("l1/")).count()
    );
    println!("pool scan  {namespaces} namespaces (1 session + l1/* + 3 ADR/convention slots)");
    println!("open       {open_ms:.1} ms (not part of recall)\n");

    let policy = InjectionPolicy::allow_all();

    // ── the cold total: a fresh process's first recall. The hook is built
    //    INSIDE the timed region because the handler builds it inside the call
    //    (`tools.rs:2442`), so the cold provider gate belongs to the recall. ──
    let (cold, full_cold) = time(|| {
        let hook = query_embed_hook();
        let has_hook = hook.is_some();
        let res = run_full(&db, query, hook.as_ref(), &policy);
        (has_hook, res)
    });
    let (cold_hook, cold_res) = cold;
    cold_res?;
    println!(
        "cold total {full_cold:.1} ms · hook {} · (this process's only cold recall — \
         its split comes from `--only gate` in a separate process)",
        if cold_hook { "Some" } else { "None" }
    );

    // ── the hook the handler would build, and the embed, both warm now ──
    let (hook, gate_ms) = time(query_embed_hook);
    // `is_real` is inherent to `LocalOnnxProvider`, not the trait: the trait
    // only exposes `is_synthetic`, which is its negation on that provider.
    let (is_synthetic, real_ms) = time(|| {
        let p = vantadb::llm::get_embedding_provider();
        p.is_synthetic()
    });
    let hook_state = if hook.is_some() { "Some" } else { "None" };
    println!(
        "gate       {gate_ms:.1} ms → hook {hook_state} · provider is_synthetic={is_synthetic} \
         (2nd construction {real_ms:.1} ms)"
    );

    // ── embed, warm (the cold total already paid the first one) ──
    let mut embed_warm = Vec::new();
    if let Some(hook) = &hook {
        let (v, first_embed) = time(|| hook(query));
        let dim = v.as_ref().map_or(0, Vec::len);
        for _ in 0..runs {
            let (_, t) = time(|| hook(query));
            embed_warm.push(t);
        }
        println!(
            "embed      first {first_embed:.1} ms · warm p50 {:.1} ms (dim {dim}, n={})",
            p50(embed_warm.clone()),
            runs
        );
    } else {
        println!("embed      skipped — the handler's hook is None (keyword mode)");
    }

    // ── the full path, warm ──
    let (first, _) = time(|| run_full(&db, query, hook.as_ref(), &policy));
    let first = first?;
    let mut full = Vec::new();
    for _ in 0..runs {
        let (res, t) = time(|| run_full(&db, query, hook.as_ref(), &policy));
        res?;
        full.push(t);
    }
    let (mode, recalled) = match &first {
        Some(r) => (
            match r.effective_mode {
                RecallMode::Keyword => "keyword",
                RecallMode::Embedding => "embedding",
                RecallMode::Hybrid => "hybrid",
            },
            r.recalled_memories.len(),
        ),
        None => ("none (Ok(None))", 0),
    };
    println!(
        "full       cold {full_cold:.1} ms · warm p50 {:.1} ms · p95 {:.1} ms · effective_mode={mode} · \
         recalled={recalled}\n",
        p50(full.clone()),
        p95(full.clone()),
    );

    // ── pieces, warm ──
    let mut persona = Vec::new();
    let mut scenes = Vec::new();
    let mut l1 = Vec::new();
    let mut persona_hit = false;
    let mut scene_count = 0usize;
    let mut pool = (0usize, 0usize, 0usize);
    for _ in 0..runs {
        let (p, t) = time(|| read_persona(&db));
        persona_hit = p?;
        persona.push(t);
        let (s, t) = time(|| read_scenes(&db));
        scene_count = s?;
        scenes.push(t);
        let (r, t) = time(|| read_l1_pool(&db));
        pool = r?;
        l1.push(t);
    }
    println!("phase            n   p50 ms   p95 ms");
    println!(
        "gate             {}   {:>6.1}   {:>6.1}",
        1, gate_ms, gate_ms
    );
    println!(
        "embed            {}   {:>6.1}   {:>6.1}",
        embed_warm.len(),
        p50(embed_warm.clone()),
        p95(embed_warm.clone())
    );
    println!(
        "persona          {}   {:>6.1}   {:>6.1}   (hit={persona_hit})",
        runs,
        p50(persona.clone()),
        p95(persona.clone())
    );
    println!(
        "scenes           {}   {:>6.1}   {:>6.1}   (entries={scene_count})",
        runs,
        p50(scenes.clone()),
        p95(scenes.clone())
    );
    println!(
        "l1 read          {}   {:>6.1}   {:>6.1}   (records={}, ns={}, vectors={})",
        runs,
        p50(l1.clone()),
        p95(l1.clone()),
        pool.0,
        pool.1,
        pool.2
    );
    println!(
        "full (warm)      {}   {:>6.1}   {:>6.1}",
        full.len(),
        p50(full.clone()),
        p95(full.clone())
    );

    // ── accounting: the sum must be able to fail ──
    let total = p50(full.clone());
    let acct = Account::new(
        total,
        vec![
            ("gate", gate_ms),
            ("embed", p50(embed_warm.clone())),
            ("persona", p50(persona.clone())),
            ("scenes", p50(scenes.clone())),
            ("l1 read", p50(l1.clone())),
        ],
    );
    println!("\n== accounting (warm p50) ==");
    println!("full                       {:>8.1} ms", acct.total);
    for (name, value) in &acct.parts {
        println!(
            "  {name:<24} {:>8.1} ms  {:>5.1} %",
            value,
            acct.pct(*value)
        );
    }
    println!(
        "  {:<24} {:>8.1} ms  {:>5.1} %",
        "sum of pieces",
        acct.sum,
        acct.pct(acct.sum)
    );
    println!(
        "  {:<24} {:>8.1} ms  {:>5.1} %   <- unaccounted (ranking/format/JSON)",
        "residual",
        acct.residual,
        acct.pct(acct.residual)
    );
    println!("cold full recall           {full_cold:>8.1} ms");

    // ── variants: neutralise one piece each ──
    println!("\n== variants (one piece moved at a time, n={runs}) ==");
    let mut variant_rows: Vec<(&str, f64)> = Vec::new();

    let mut no_embed = Vec::new();
    for _ in 0..runs {
        let (r, t) = time(|| run_full(&db, query, None, &policy));
        r?;
        no_embed.push(t);
    }
    variant_rows.push(("no-embed (hook=None)", p50(no_embed)));

    let mut no_l1 = Vec::new();
    for _ in 0..runs {
        let (r, t) = time(|| run_full(&db, "", hook.as_ref(), &policy));
        r?;
        no_l1.push(t);
    }
    variant_rows.push(("no-l1 (empty user_text)", p50(no_l1)));

    let l1_only = InjectionPolicy::from_prefixes(["l1"]);
    let mut no_persona = Vec::new();
    for _ in 0..runs {
        let (r, t) = time(|| run_full(&db, query, hook.as_ref(), &l1_only));
        r?;
        no_persona.push(t);
    }
    variant_rows.push(("no-persona-scenes (ACL l1)", p50(no_persona)));

    println!("variant                        p50 ms   delta vs full");
    for (name, value) in &variant_rows {
        println!("{name:<30} {value:>7.1}   {:>+8.1}", value - total);
    }
    println!(
        "\ncross-check: no-embed delta {:+.1} ms vs direct embed {:+.1} ms · \
         no-l1 delta {:+.1} ms vs direct l1 {:+.1} ms",
        variant_rows[0].1 - total,
        acct.parts[1].1,
        variant_rows[1].1 - total,
        acct.parts[4].1,
    );

    // ── FIND-928 guard: the provider must stay unconstructed without vectors ──
    println!("\n== guard (FIND-928) ==");
    println!("pool       {records} records · {with_vector} with a usable vector");
    println!("note       the rows below time the recall body only: the handler's own");
    println!("           gate (`query_embed_hook` in tools.rs) is the caller's and is");
    println!("           reported above as `cold total`");
    // The instrument is the hook itself: it sleeps 1.9 s per call, so a guard
    // that leaks shows up as seconds, not as a rounding difference.
    let expensive_calls = Arc::new(AtomicUsize::new(0));
    let expensive = counting_hook(expensive_hook(), Arc::clone(&expensive_calls));
    let mut expensive_runs = Vec::new();
    for _ in 0..runs {
        let (r, t) = time(|| run_full(&db, query, Some(&expensive), &policy));
        r?;
        expensive_runs.push(t);
    }
    println!(
        "recall + hook that sleeps 1900 ms  p50 {:.1} ms · p95 {:.1} ms · hook calls {}",
        p50(expensive_runs.clone()),
        p95(expensive_runs.clone()),
        expensive_calls.load(Ordering::SeqCst)
    );

    let real_calls = Arc::new(AtomicUsize::new(0));
    let real = counting_hook(
        hook.clone()
            .ok_or_else(|| "no real provider hook available".to_string())?,
        Arc::clone(&real_calls),
    );
    let (real_res, real_ms) = time(|| run_full(&db, query, Some(&real), &policy));
    let real_res = real_res?;
    println!(
        "recall + real provider hook        {real_ms:.1} ms · hook calls {} · effective_mode={}",
        real_calls.load(Ordering::SeqCst),
        mode_label(&real_res)
    );

    Ok(())
}

/// Mode label for a recall outcome (the same names the MCP envelope uses).
fn mode_label(result: &Option<RecallResult>) -> &'static str {
    match result {
        Some(r) => match r.effective_mode {
            RecallMode::Keyword => "keyword",
            RecallMode::Embedding => "embedding",
            RecallMode::Hybrid => "hybrid",
        },
        None => "none (Ok(None))",
    }
}

// ── selftest ───────────────────────────────────────────────────────────

/// A complete L1 record with no vector: the payload shape the recall decodes.
/// The dense vector (when there is one) rides on the node, not in the payload,
/// which is how `sdk_to_memory_record` attaches it at read time.
fn bare_record(id: &str, content: &str, session: &str) -> MemoryRecord {
    MemoryRecord {
        id: id.into(),
        content: content.into(),
        memory_type: MemoryType::Episodic,
        priority: 50,
        scene_name: String::new(),
        source_message_ids: Vec::new(),
        metadata: serde_json::Value::Null,
        timestamps: Vec::new(),
        created_at: "2026-12-01T00:00:00Z".into(),
        updated_at: "2026-12-01T00:00:00Z".into(),
        version: 1,
        session_key: session.into(),
        session_id: String::new(),
        task_id: None,
        team_id: None,
        user_id: None,
        agent_id: Some("default".into()),
        vector: None,
        heat: 0,
        superseded_by: None,
    }
}

fn selftest() -> Result<(), String> {
    // 1. The accounting must be able to report a residual, and must not hide one.
    let a = Account::new(100.0, vec![("x", 30.0), ("y", 50.0)]);
    assert!((a.sum - 80.0).abs() < 1e-9, "sum: {}", a.sum);
    assert!((a.residual - 20.0).abs() < 1e-9, "residual: {}", a.residual);
    assert!((a.pct(30.0) - 30.0).abs() < 1e-9);
    // A total of zero must not divide by zero.
    assert_eq!(Account::new(0.0, vec![("x", 0.0)]).pct(0.0), 0.0);
    // Percentiles: nearest-rank, no interpolation.
    assert_eq!(p50(vec![5.0, 1.0, 3.0]), 3.0);
    assert_eq!(p95(vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0]), 7.0);

    // 2. The handler's config replication is the one the row measured against.
    let cfg = handler_config();
    assert_eq!(cfg.mode, RecallMode::Hybrid);
    assert_eq!(cfg.scope, RecallScope::Agent);
    assert_eq!(cfg.max_results, HANDLER_TOP_K);
    assert!(!cfg.core_search, "the MCP tool has not adopted core_search");

    // 3. A supplied hook must actually engage the vector arm — otherwise
    //    "embedding costs X" would describe a path that never ran.
    let db = Embedded::in_memory().map_err(|e| e.to_string())?;
    let ns = l1_namespace("selftest");
    let record = bare_record(
        "selftest-1",
        "the embedding arm must rank this record",
        "selftest",
    );
    let payload = serde_json::to_string(&record).map_err(|e| e.to_string())?;
    db.put(vantadb::sdk::MemoryInput::new(&ns, &record.id, &payload).with_vector(vec![0.25f32; 8]))
        .map_err(|e| e.to_string())?;

    let calls = Arc::new(AtomicUsize::new(0));
    let hook = counting_hook(Arc::new(|_| Some(vec![0.25f32; 8])), Arc::clone(&calls));
    let res = perform_auto_recall_governed(
        &db,
        params("embedding arm", handler_config()),
        Some(&hook),
        &InjectionPolicy::allow_all(),
    )
    .map_err(|e| e.to_string())?
    .ok_or_else(|| "selftest recall returned Ok(None)".to_string())?;
    // The handler's mode is `Hybrid`, so a hook that engages reports `Hybrid`
    // (not `Embedding`) — the discriminating check is against `Keyword`.
    assert_eq!(
        res.effective_mode,
        RecallMode::Hybrid,
        "a supplied hook must engage the vector arm (got {:?})",
        res.effective_mode
    );
    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "a record with a usable vector must still reach the provider exactly once"
    );
    assert_eq!(res.recalled_memories.len(), 1);
    // Same store, no hook → the arm cannot engage: the mode degrades to
    // `Keyword`. Without this half, "the hook ran" would be unfalsifiable.
    let degraded = perform_auto_recall_governed(
        &db,
        params("embedding arm", handler_config()),
        None,
        &InjectionPolicy::allow_all(),
    )
    .map_err(|e| e.to_string())?
    .ok_or_else(|| "selftest recall (no hook) returned Ok(None)".to_string())?;
    assert_eq!(
        degraded.effective_mode,
        RecallMode::Keyword,
        "without a hook the mode must degrade to Keyword"
    );

    // 4. The census filter counts what the recall scans, not what exists.
    let (records, namespaces, _vectors) = read_l1_pool(&db)?;
    assert_eq!(records, 1, "pool must find the one L1 record");
    assert!(
        namespaces >= 1,
        "the current session namespace is always scanned"
    );

    println!("selftest OK");
    Ok(())
}

// ── cold primitives (separate process; the only way to measure them cold) ──

/// `--only vectors`: the other side of the guard. A pool WITH a usable vector
/// must still reach the provider — one call, the same arm as before — so the
/// guard cannot be "fixed" by never embedding anything.
fn vector_arm_check() -> Result<(), String> {
    let db = Embedded::in_memory().map_err(|e| e.to_string())?;
    let session = "selftest-vectors";
    let ns = l1_namespace(session);
    let rec = bare_record("v1", "deploy pipeline postgres", session);
    let payload = serde_json::to_string(&rec).map_err(|e| e.to_string())?;
    db.put(vantadb::sdk::MemoryInput::new(&ns, &rec.id, &payload).with_vector(vec![0.25f32; 8]))
        .map_err(|e| e.to_string())?;

    let policy = InjectionPolicy::allow_all();
    let run = |hook: &EmbedFn| {
        perform_auto_recall_governed(
            &db,
            AutoRecallParams {
                user_text: "deploy pipeline",
                session_key: session,
                isolation: Some(ProfileIsolation::default()),
                config: RecallConfig {
                    scope: RecallScope::Session,
                    ..handler_config()
                },
            },
            Some(hook),
            &policy,
        )
        .map_err(|e| e.to_string())
    };

    let expensive_calls = Arc::new(AtomicUsize::new(0));
    let expensive = counting_hook(expensive_hook(), Arc::clone(&expensive_calls));
    let (res, ms) = time(|| run(&expensive));
    let res = res?;
    println!(
        "recall + hook that sleeps 1900 ms  {ms:.1} ms · hook calls {} · effective_mode={}",
        expensive_calls.load(Ordering::SeqCst),
        mode_label(&res)
    );

    let real_calls = Arc::new(AtomicUsize::new(0));
    let real = counting_hook(
        Arc::new(|_| Some(vec![0.25f32; 8])),
        Arc::clone(&real_calls),
    );
    let (res, ms) = time(|| run(&real));
    let res = res?;
    println!(
        "recall + vector hook               {ms:.1} ms · hook calls {} · effective_mode={} · recalled={}",
        real_calls.load(Ordering::SeqCst),
        mode_label(&res),
        res.as_ref().map_or(0, |r| r.recalled_memories.len())
    );
    Ok(())
}

/// `--only gate`: the cold provider gate + the cold embed, in a fresh process.
/// This is the only place the cold cost of each primitive can be measured: in
/// the matrix run, the cold total has already warmed both.
fn cold_primitives(store: &str, query: &str) -> Result<(), String> {
    let db = Embedded::open(store).map_err(|e| format!("open {store}: {e}"))?;
    drop(db);
    let (hook, gate_ms) = time(query_embed_hook);
    let hook = hook.ok_or_else(|| "hook is None — provider is synthetic".to_string())?;
    let (vector, embed_ms) = time(|| hook(query));
    println!("gate_cold_ms   {gate_ms:.1}");
    println!("embed_cold_ms  {embed_ms:.1}");
    println!("dim            {}", vector.map_or(0, |v| v.len()));
    Ok(())
}

/// `--only full`: the cold total, in a fresh process (one sample per process;
/// run it three times for n=3).
fn cold_total(store: &str, query: &str) -> Result<(), String> {
    let db = Embedded::open(store).map_err(|e| format!("open {store}: {e}"))?;
    let policy = InjectionPolicy::allow_all();
    let (res, ms) = time(|| {
        let hook = query_embed_hook();
        run_full(&db, query, hook.as_ref(), &policy)
    });
    res?;
    println!("full_cold_ms   {ms:.1}");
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

    let store = value("--store", "C:/Users/Eros/.vantadb");
    let query = value("--query", DEFAULT_QUERY);
    let runs: usize = value("--runs", "7").parse().unwrap_or(7);
    let only = value("--only", "all");
    let outcome = match only.as_str() {
        "gate" => cold_primitives(&store, &query),
        "full" => cold_total(&store, &query),
        "vectors" => vector_arm_check(),
        _ => measure(&store, &query, runs),
    };
    if let Err(e) = outcome {
        eprintln!("probe FAILED: {e}");
        std::process::exit(1);
    }
}
