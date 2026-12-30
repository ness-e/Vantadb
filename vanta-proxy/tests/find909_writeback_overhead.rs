// ponytail: blanket allow - unwraps with documented invariants; instrument, not gate.
#![allow(clippy::expect_used, clippy::unwrap_used)]
//! FIND-909 — per-request cost of [`WriteBack::track`].
//!
//! `#[ignore]`: measurement instrument, not a gate. A wall-clock threshold in
//! the suite would be a flaky test by design (Regla 2). Run it explicitly:
//!
//! ```text
//! cargo test -p vanta-proxy --test find909_writeback_overhead -- --ignored --nocapture
//! ```
//!
//! Arms, same binary, same run, samples interleaved (order balanced both ways):
//!
//! | arm | `WriteBack` | session header | isolates |
//! |-----|-------------|----------------|----------|
//! | A   | enabled     | yes            | production |
//! | B   | disabled    | yes            | A - B = `track` alone |
//! | C   | disabled    | no             | B - C = capture block (parse + job build) |
//!
//! The criterion ([`CRITERION_MAX_OVERHEAD_PCT`]) was fixed in the task file and
//! here **before** the first run, and has no pace clause: it is evaluated on the
//! harshest regime measured (back-to-back requests) and every other regime is
//! published next to it, never instead of it.
//!
//! Positive control: arm A must leave records in `proxy-turns`, arm B zero.
//! Without it, "0 % overhead" could just mean the capture path never fired.

use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::{routing::post, Json, Router};
use serde_json::{json, Value};
use vanta_proxy::config::{ProxyConfig, ServerConfig, UpstreamConfig};
use vanta_proxy::server;
use vanta_proxy::writeback::{L0Future, L0Job, WriteBack};
use vantadb::sdk::{Embedded, MemoryInput, MemoryMetadata};

const USER_KEY: &str = "sk-find909";
const SESSION: &str = "find909-session";
const TURNS_NAMESPACE: &str = "proxy-turns";
const SAMPLES: usize = 200;
const WARMUP: usize = 20;
const PACED_SAMPLES: usize = 40;
const PACED_WARMUP: usize = 5;
const PACED_GAP_MS: u64 = 30;
const REPS: usize = 2;
const MICRO_CALLS: usize = 20_000;
const PUT_CALLS: usize = 200;

/// Fixed before the first run. Overhead above this = defect, below = declared cost.
const CRITERION_MAX_OVERHEAD_PCT: f64 = 5.0;

fn seeded_engine() -> Arc<vantadb::storage::StorageEngine> {
    let config = vantadb::config::Config {
        backend_kind: vantadb::storage::BackendKind::InMemory,
        read_only: false,
        ..vantadb::config::Config::default()
    };
    let engine =
        vantadb::storage::StorageEngine::open_with_config(":memory:", Some(config)).unwrap();
    let mut fields: std::collections::HashMap<String, vantadb::node::FieldValue> =
        std::collections::HashMap::new();
    fields.insert(
        "user_key".to_string(),
        vantadb::node::FieldValue::String(USER_KEY.to_string()),
    );
    vantadb::entity::EntityStore::new(&engine)
        .set(vantadb::entity::EntityWrite {
            namespace: "default",
            collection: "user",
            id: "usr-909",
            fields,
        })
        .unwrap();
    Arc::new(engine)
}

async fn spawn(router: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    format!("http://{addr}")
}

fn cfg(upstream: &str) -> ProxyConfig {
    ProxyConfig {
        report: Default::default(),
        cost: Default::default(),
        // Rate limiting is out of scope and would 429 the run after one window:
        // all arms share a single (space, model) bucket.
        server: ServerConfig {
            rate_limit_per_minute: 1_000_000,
            ..ServerConfig::default()
        },
        upstream: UpstreamConfig {
            url: upstream.to_string(),
            api_key: String::new(),
            forward_timeout_secs: 600,
            models: Vec::new(),
            retry_post_on_429: false,
        },
        upstreams: Vec::new(),
        auth: vanta_proxy::config::AuthConfig::default(),
        mem_command: vanta_proxy::config::MemCommandConfig::default(),
        writeback: vanta_proxy::config::WritebackConfig::default(),
        cache: Default::default(),
        routing: Default::default(),
        redact: Default::default(),
        context: Default::default(),
        guardrails: Default::default(),
        translate: Default::default(),
        injection: Default::default(),
        envelope: Default::default(),
    }
}

/// Real proxy router with the write-back coordinator forced to `enabled`.
async fn proxy_with(upstream: &str, enabled: bool) -> (String, Arc<Embedded>) {
    let mut state = server::AppState::from_engine(cfg(upstream), seeded_engine()).unwrap();
    // Both arms keep `persist_path: None` — persistence only matters on failure.
    state.writeback = Arc::new(WriteBack::with_enabled(None, enabled));
    let memory = state.memory.clone();
    (spawn(server::router(state)).await, memory)
}

/// One timed round trip: send, then drain the body so the response is fully served.
async fn timed(
    client: &reqwest::Client,
    url: &str,
    session: bool,
    body: &Value,
) -> (Duration, bool) {
    let mut req = client
        .post(format!("{url}/claude-code/space-42/v1/chat/completions"))
        .header("content-type", "application/json")
        .header("authorization", "Bearer test-key-123")
        .header("x-vanta-user-key", USER_KEY)
        .json(body);
    if session {
        req = req.header("x-vanta-session", SESSION);
    }
    let started = Instant::now();
    let ok = match req.send().await {
        Ok(resp) => resp.status().is_success() && resp.text().await.is_ok(),
        Err(_) => false,
    };
    (started.elapsed(), ok)
}

fn median_ms(samples: &[Duration]) -> f64 {
    let mut v: Vec<f64> = samples.iter().map(|d| d.as_secs_f64() * 1000.0).collect();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn noop_job() -> L0Job {
    Arc::new(|| Box::pin(async { Ok(()) }) as L0Future)
}

fn loop_ns(wb: &WriteBack, job: &L0Job) -> f64 {
    let started = Instant::now();
    for _ in 0..MICRO_CALLS {
        wb.track("turn:micro", job.clone());
    }
    started.elapsed().as_nanos() as f64 / MICRO_CALLS as f64
}

/// Critical-path cost of `track` alone: a current-thread runtime with no
/// `block_on` never polls the spawned tasks, so the loop pays exactly the
/// enqueue (what the request path pays), not the job's execution.
fn micro_ns_per_call() -> (f64, f64) {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let out = {
        let _guard = rt.enter();
        let job = noop_job();
        let on = WriteBack::new(None);
        let off = WriteBack::with_enabled(None, false);
        (loop_ns(&on, &job), loop_ns(&off, &job))
    };
    rt.shutdown_background();
    out
}

/// Detached work per request, isolated: the capture job does two `put`s into
/// the shared engine (`proxy-turns` + `l1/{session}`). This measures one of
/// them on a fresh engine — the mechanism behind any CPU-side delta.
fn single_put_ms() -> f64 {
    let memory = Embedded::from_engine(seeded_engine());
    let payload =
        "{\"session\":\"find909-session\",\"protocol\":\"openai\",\"space\":\"space-42\",\
                   \"model\":\"gpt-test\",\"text\":\"contame algo del proxy\"}";
    let mut samples = Vec::with_capacity(PUT_CALLS);
    for i in 0..PUT_CALLS {
        let input = MemoryInput {
            namespace: TURNS_NAMESPACE.into(),
            key: format!("put-bench-{i}"),
            payload: payload.into(),
            metadata: MemoryMetadata::new(),
            vector: None,
            sparse_vector: None,
            ttl_ms: None,
            ..Default::default()
        };
        let started = Instant::now();
        memory.put(input).unwrap();
        samples.push(started.elapsed());
    }
    median_ms(&samples)
}

struct ArmSamples {
    a: Vec<Duration>,
    b: Vec<Duration>,
    c: Vec<Duration>,
    errors: u32,
}

/// One measurement phase: `samples` interleaved A/B/C rounds (plus `warmup`
/// discarded). Arm order alternates per round so neither arm always pays for
/// the previous arm's detached job.
async fn run_arms(
    url_on: &str,
    url_off: &str,
    samples: usize,
    warmup: usize,
    gap_ms: u64,
) -> ArmSamples {
    let client = reqwest::Client::new();
    let body = json!({
        "model": "gpt-test",
        "messages": [{ "role": "user", "content": "contame algo del proxy" }]
    });
    let mut out = ArmSamples {
        a: Vec::with_capacity(samples),
        b: Vec::with_capacity(samples),
        c: Vec::with_capacity(samples),
        errors: 0,
    };
    for i in 0..(samples + warmup) {
        let (ta, oka, tb, okb, tc, okc) = if i % 2 == 0 {
            let (ta, oka) = timed(&client, url_on, true, &body).await;
            let (tb, okb) = timed(&client, url_off, true, &body).await;
            let (tc, okc) = timed(&client, url_off, false, &body).await;
            (ta, oka, tb, okb, tc, okc)
        } else {
            let (tc, okc) = timed(&client, url_off, false, &body).await;
            let (tb, okb) = timed(&client, url_off, true, &body).await;
            let (ta, oka) = timed(&client, url_on, true, &body).await;
            (ta, oka, tb, okb, tc, okc)
        };
        out.errors += u32::from(!oka) + u32::from(!okb) + u32::from(!okc);
        if i >= warmup {
            out.a.push(ta);
            out.b.push(tb);
            out.c.push(tc);
        }
        if gap_ms > 0 {
            tokio::time::sleep(Duration::from_millis(gap_ms)).await;
        }
    }
    out
}

fn pcts(s: &ArmSamples) -> (f64, f64, f64, f64, f64) {
    let p50_a = median_ms(&s.a);
    let p50_b = median_ms(&s.b);
    let p50_c = median_ms(&s.c);
    let delta = p50_a - p50_b;
    let pct = if p50_b > 0.0 {
        delta / p50_b * 100.0
    } else {
        f64::NAN
    };
    (p50_a, p50_b, p50_c, delta, pct)
}

/// Mock upstream: a realistic small chat completion.
fn upstream_router() -> Router {
    Router::new().route(
        "/v1/chat/completions",
        post(|| async {
            Json(json!({
                "id": "chatcmpl-909",
                "object": "chat.completion",
                "model": "gpt-test",
                "choices": [{
                    "index": 0,
                    "message": { "role": "assistant", "content": "hola" },
                    "finish_reason": "stop"
                }],
                "usage": { "prompt_tokens": 9, "completion_tokens": 2, "total_tokens": 11 }
            }))
        }),
    )
}

async fn e2e() -> Value {
    let upstream = spawn(upstream_router()).await;

    // Phase 1 (x2 reps): back-to-back requests — the harshest regime.
    let mut unpaced = Vec::new();
    let mut captured_on = 0u64;
    let mut captured_off = 0u64;
    let mut errors = 0u32;
    for _ in 0..REPS {
        let (url_on, mem_on) = proxy_with(&upstream, true).await;
        let (url_off, mem_off) = proxy_with(&upstream, false).await;
        let s = run_arms(&url_on, &url_off, SAMPLES, WARMUP, 0).await;
        errors += s.errors;
        let (p50_a, p50_b, p50_c, delta, pct) = pcts(&s);
        unpaced.push(json!({
            "p50_ms": { "track_on": p50_a, "track_off": p50_b, "no_session": p50_c },
            "delta_ms": { "track_on_minus_off": delta, "capture_block": p50_b - p50_c },
            "overhead_pct": { "of_track_alone": pct,
                              "of_capture_block": (p50_b - p50_c) / p50_c * 100.0 },
            "samples_per_arm": s.a.len()
        }));
        // Positive control on the first rep: detached jobs, so poll.
        if captured_on == 0 {
            for _ in 0..100 {
                captured_on = mem_on.count(TURNS_NAMESPACE, None).unwrap_or(0);
                if captured_on > 0 {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
            captured_off = mem_off.count(TURNS_NAMESPACE, None).unwrap_or(0);
        }
    }

    // Phase 2: one request every PACED_GAP_MS — chat pacing, detached work has room.
    let mut paced = Vec::new();
    for _ in 0..REPS {
        let (url_on, _) = proxy_with(&upstream, true).await;
        let (url_off, _) = proxy_with(&upstream, false).await;
        let s = run_arms(&url_on, &url_off, PACED_SAMPLES, PACED_WARMUP, PACED_GAP_MS).await;
        errors += s.errors;
        let (p50_a, p50_b, p50_c, delta, pct) = pcts(&s);
        paced.push(json!({
            "p50_ms": { "track_on": p50_a, "track_off": p50_b, "no_session": p50_c },
            "delta_ms": { "track_on_minus_off": delta, "capture_block": p50_b - p50_c },
            "overhead_pct": { "of_track_alone": pct,
                              "of_capture_block": (p50_b - p50_c) / p50_c * 100.0 },
            "samples_per_arm": s.a.len()
        }));
    }

    let worst_unpaced = unpaced
        .iter()
        .filter_map(|r| r["overhead_pct"]["of_track_alone"].as_f64())
        .fold(f64::NEG_INFINITY, f64::max);

    json!({
        "unpaced": unpaced,
        "paced": { "gap_ms": PACED_GAP_MS, "reps": paced },
        "criterion": {
            "name": "writeback_track_overhead_pct_of_p50_without_writeback",
            "max_pct": CRITERION_MAX_OVERHEAD_PCT,
            "evaluated_on": "worst unpaced rep (the criterion has no pace clause)",
            "measured_pct": worst_unpaced,
            "result": if worst_unpaced <= CRITERION_MAX_OVERHEAD_PCT { "MET" } else { "VIOLATED" },
            "fixed_before_measurement": true
        },
        "positive_control": {
            "namespace": TURNS_NAMESPACE,
            "turns_captured_track_on": captured_on,
            "turns_captured_track_off": captured_off,
            "ok": captured_on > 0 && captured_off == 0
        },
        "poblacion": { "samples_per_arm_unpaced": SAMPLES, "warmup_discarded_unpaced": WARMUP,
                       "samples_per_arm_paced": PACED_SAMPLES, "warmup_discarded_paced": PACED_WARMUP,
                       "requests_total": REPS * ((SAMPLES + WARMUP) + (PACED_SAMPLES + PACED_WARMUP)) * 3,
                       "reps": REPS, "errors": errors, "arms": 3 },
        "load_note": std::env::var("FIND909_LOAD").unwrap_or_default()
    })
}

#[test]
#[ignore = "measurement instrument (FIND-909); a timing threshold in the suite would be flaky"]
fn measure_writeback_track_overhead() {
    let (ns_on, ns_off) = micro_ns_per_call();
    let put_ms = single_put_ms();

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let workers = std::thread::available_parallelism().map_or(0, std::num::NonZeroUsize::get);
    let mut report = rt.block_on(e2e());

    let obj = report.as_object_mut().unwrap();
    obj.insert(
        "micro_ns_per_call".into(),
        json!({
            "track_enabled": ns_on,
            "track_disabled": ns_off,
            "critical_path_delta": ns_on - ns_off,
            "calls": MICRO_CALLS
        }),
    );
    obj.insert(
        "detached_job".into(),
        json!({
            "single_put_ms": put_ms,
            "note": "the real job does 2 puts + serde; this is one put on a fresh engine",
            "calls": PUT_CALLS
        }),
    );
    obj.insert(
        "environment".into(),
        json!({
            "os": std::env::consts::OS, "arch": std::env::consts::ARCH,
            "tokio_workers": workers, "engine": "InMemory", "persist_path": null
        }),
    );

    let out = std::env::var("FIND909_JSON")
        .unwrap_or_else(|_| "../evals/results/find909_writeback_overhead.json".to_string());
    if let Some(dir) = std::path::Path::new(&out).parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let text = serde_json::to_string_pretty(&report).unwrap();
    std::fs::write(&out, format!("{text}\n")).expect("write FIND-909 report");
    println!("{text}");

    let control = &report["positive_control"];
    let errors = report["poblacion"]["errors"].as_u64().unwrap();
    let met = report["criterion"]["result"] == "MET";
    let measured = report["criterion"]["measured_pct"].as_f64().unwrap();

    assert_eq!(errors, 0, "every timed request must succeed");
    assert_eq!(
        control["ok"], true,
        "positive control failed: track-on captured {} turns, track-off captured {} \
         (expected >0 and 0) — a 0 % overhead without captures would be vacuous",
        control["turns_captured_track_on"], control["turns_captured_track_off"]
    );
    assert!(
        met,
        "FIND-909 VIOLATED: WriteBack::track overhead {measured:.3} % of the write-back-free p50 \
         exceeds the fixed {CRITERION_MAX_OVERHEAD_PCT} % criterion"
    );
}
