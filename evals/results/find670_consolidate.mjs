// FIND-670: consolidate the 3+3 interleaved runs of `encrypted_p99` into the
// published artifact. One file per invocation (evals/results/find670_<tag>.results.txt),
// written by the bench itself; the load log comes from find670_run.ps1 (or the
// inline sampler for the direct-exe runs).
// The protocol is fixed before the numbers (BENCHMARKS.md §22.4): 3 plaintext + 3
// encrypted, interleaved, gate A if max(plain) x 1.15 < min(enc), gate B if
// max(enc) < min(plain) x 1.15.
import { readFileSync, writeFileSync, existsSync } from "node:fs";

const TAGS = (process.env.FIND670_TAGS ?? "P1,E1,P2,E2,P3,E3")
  .split(",")
  .map((t) => [t.trim(), t.trim().startsWith("E")]);
const dir = "evals/results";
const kv = (line) =>
  Object.fromEntries(
    [...line.matchAll(/([A-Za-z_][\w]*)="?([^\s"]+)"?/g)].map((m) => [m[1], m[2]]),
  );
const num = (v) => (v === undefined ? null : Number.parseFloat(v));

function parseRun(tag) {
  const path = `${dir}/find670_${tag}.results.txt`;
  if (!existsSync(path)) throw new Error(`missing ${path} — run the 3+3 first`);
  const lines = readFileSync(path, "utf8").split(/\r?\n/);
  const one = (prefix) => {
    const line = lines.find((l) => l.startsWith(prefix));
    if (!line) throw new Error(`${tag}: no line starting with ${prefix}`);
    return kv(line);
  };
  const median = one("encrypted_p99 MEDIAN");
  const expected = tag.startsWith("E") ? "encrypted" : "plaintext";
  if (median.mode !== expected)
    throw new Error(`${tag}: mode=${median.mode}, expected ${expected}`);
  const run = { tag, mode: median.mode, median };
  run.wal_version = median.wal_version;
  for (const key of [
    "insert_s",
    "search_p50_ms",
    "search_p95_ms",
    "search_p99_ms",
    "flush_s",
    "cold_s",
    "hits",
  ]) {
    run[key] = num(median[key]);
  }
  run.ram_bound = median.ram_bound;
  // The criterion estimate of the pass (mean, last `time: [...]` of the log).
  const logPath = `${dir}/find670_${tag}.log.txt`;
  if (existsSync(logPath)) {
    const times = [...readFileSync(logPath, "utf8").matchAll(/time:\s*\[([^\]]+)\]/g)];
    if (times.length) {
      // criterion prints "lower estimate upper", each with its own unit: take the estimate.
      const toks = times.at(-1)[1].trim().split(/\s+/);
      const unit = { ns: 1e-9, µs: 1e-6, us: 1e-6, ms: 1e-3, s: 1 }[toks[3]] ?? 1;
      run.criterion_mean_s = Number((Number.parseFloat(toks[2]) * unit).toFixed(4));
      run.criterion_raw = times.at(-1)[1].trim();
    }
  }
  if (run.mode === "encrypted") {
    run.probe = {
      total: one("encrypted_p99 PROBE TOTAL"),
      indirection: one("encrypted_p99 PROBE INDIRECTION"),
      mirror: one("encrypted_p99 PROBE MIRROR"),
      q_p50: one("encrypted_p99 PROBE q_p50"),
      q_p95: one("encrypted_p99 PROBE q_p95"),
      q_p99: one("encrypted_p99 PROBE q_p99"),
    };
    run.fsync_probe = one("encrypted_p99 FSYNC_PROBE");
    run.open_probe = one("encrypted_p99 OPEN_PROBE");
  }
  return run;
}

const runs = TAGS.map(([tag]) => parseRun(tag));
const plain = runs.filter((r) => r.mode === "plaintext");
const enc = runs.filter((r) => r.mode === "encrypted");
if (plain.length !== enc.length) throw new Error(`expected N+N, got ${plain.length}+${enc.length}`);
for (const r of runs)
  if (r.ram_bound !== "ok") throw new Error(`${r.tag}: ram_bound=${r.ram_bound} — not publishable`);

const medianOf = (xs) => {
  const s = [...xs].sort((a, b) => a - b);
  const m = s.length >> 1;
  return s.length % 2 ? s[m] : (s[m - 1] + s[m]) / 2;
};
const metric = (key) => ({
  plaintext: plain.map((r) => r[key]),
  encrypted: enc.map((r) => r[key]),
  median_plaintext: medianOf(plain.map((r) => r[key])),
  median_encrypted: medianOf(enc.map((r) => r[key])),
  delta_median_pct: Number(
    ((medianOf(enc.map((r) => r[key])) / medianOf(plain.map((r) => r[key])) - 1) * 100).toFixed(2),
  ),
  paired_delta_pct: plain.map((p, i) => Number(((enc[i][key] / p[key] - 1) * 100).toFixed(2))),
});
const metrics = {};
for (const key of [
  "search_p50_ms",
  "search_p95_ms",
  "search_p99_ms",
  "insert_s",
  "flush_s",
  "cold_s",
])
  metrics[key] = metric(key);
metrics.criterion_mean_s = metric("criterion_mean_s");
// Bands for p50/p95/p99 with §22.4's pre-registered rule (the ADR's budget metric is the p99;
// the other two are published for context).
const bands = {};
for (const key of ["search_p50_ms", "search_p95_ms", "search_p99_ms"]) {
  const p = metrics[key];
  const maxP = Math.max(...p.plaintext);
  const minP = Math.min(...p.plaintext);
  const maxE = Math.max(...p.encrypted);
  const minE = Math.min(...p.encrypted);
  bands[key] = {
    gate_A_budget_violated: maxP * 1.15 < minE,
    gate_B_budget_met: maxE < minP * 1.15,
    max_plaintext: maxP,
    min_encrypted: minE,
    max_encrypted: maxE,
    min_plaintext: minP,
  };
}

const loadPath = `${dir}/find670_load.txt`;
const load = existsSync(loadPath) ? readFileSync(loadPath, "utf8").trim().split(/\r?\n/) : [];

const out = {
  benchmark: "encrypted_p99",
  finding: "FIND-670",
  timestamp: new Date().toISOString(),
  question:
    "Tras el espejo descifrado de FIND-598, ¿qué queda del coste del cifrado en el 3+3 intercalado, y de dónde salen cold start, p50 y el flush bimodal?",
  command: {
    bench:
      "ENCRYPTED_P99_SCALE=25000 ENCRYPTED_P99_RUNS=1 ENCRYPTED_P99_PROBE=1 cargo bench -p vantadb --bench encrypted_p99 -j 2 [--features encryption]",
    exe: "target/release/deps/encrypted_p99-<hash>.exe --bench (copiados a evals/results/find670_{plain,enc}.exe para evitar rebuilds por feature)",
    protocol: "3+3 interleaved (P1 E1 P2 E2 P3 E3), one invocation = one run",
    driver: "evals/results/find670_run.ps1",
    consolidate: "node evals/results/find670_consolidate.mjs",
  },
  bench_source: "benches/encrypted_p99.rs",
  dataset: "GloVe-100 (data/benchmark/glove-100), 25000 x 100d, 1000 queries, top_k=10",
  load_log: load,
  runs,
  metrics,
  bands,
};
writeFileSync(`${dir}/encrypted_p99_2026-12-19_find670.json`, JSON.stringify(out, null, 2));
console.log(`wrote evals/results/encrypted_p99_2026-12-19_find670.json (${runs.length} runs)`);
for (const [key, m] of Object.entries(metrics)) {
  console.log(
    `${key}: plain ${m.median_plaintext} enc ${m.median_encrypted} Δmed ${
      m.delta_median_pct
    }% pairs ${m.paired_delta_pct.join(" / ")}`,
  );
}
console.log("bands:", JSON.stringify(bands, null, 1));
