// EGO-13 bench: the *same* vectors, the *same* binding, two encodings.
//
// Measures the JS<->native boundary cost of `Float32Array` (bulk copy via
// `slice.to_vec()`) vs `number[]` (serde JSON walk), controlling for order bias
// (alternating plain->typed / typed->plain rounds), allocation inside the loop
// (`Float32Array` buffers pre-built outside the timer), and V8 GC pressure
// (`--expose-gc` heapUsed/external deltas).
//
//   node --expose-gc bench/bench-typed-vectors.mjs
//   node --expose-gc bench/bench-typed-vectors.mjs --records 2000 --dim 1536 --searches 300 --rounds 3
//
// Prints a human table and one JSON line (machine-readable).

import { performance } from "node:perf_hooks";
import { VantaDb } from "../index.js";

const argv = process.argv.slice(2);
const arg = (name, fallback) => {
  const i = argv.indexOf(`--${name}`);
  if (i === -1) return fallback;
  const v = argv[i + 1];
  const n = Number(v);
  return Number.isFinite(n) ? n : fallback;
};

const RECORDS = arg("records", 2000);
const DIM = arg("dim", 384);
const SEARCHES = arg("searches", 300);
const ROUNDS = Math.max(1, arg("rounds", 3));
const BATCH = 100;

let seed = 42;
const rand = () => {
  seed = (seed * 1103515245 + 12345) % 2147483648;
  return seed / 2147483648 - 0.5;
};
const makeVector = () => {
  const v = new Array(DIM);
  for (let i = 0; i < DIM; i++) v[i] = rand();
  return v;
};

const round = (n) => Math.round(n * 100) / 100;
const pct = (sorted, p) =>
  sorted[Math.min(sorted.length - 1, Math.floor((p / 100) * sorted.length))];
const stats = (samples) => {
  const s = [...samples].sort((a, b) => a - b);
  return {
    n: s.length,
    p50: round(pct(s, 50)),
    p95: round(pct(s, 95)),
    p99: round(pct(s, 99)),
  };
};
const median = (xs) => {
  const s = [...xs].sort((a, b) => a - b);
  return round(s[Math.floor(s.length / 2)]);
};

// Pre-build identical payloads and pre-allocated Float32Arrays outside timers.
const baseRecords = [];
for (let i = 0; i < RECORDS; i++) {
  baseRecords.push({ namespace: "bench", key: `k${i}`, payload: `doc ${i}` });
}
const plainVectors = baseRecords.map(() => makeVector());
const typedVectors = plainVectors.map((v) => new Float32Array(v));
const plainQueries = Array.from({ length: SEARCHES }, () => makeVector());
const typedQueries = plainQueries.map((q) => new Float32Array(q));

const maybeGc = () => {
  if (typeof globalThis.gc === "function") globalThis.gc();
};

const toKB = (bytes) => round(bytes / 1024);

async function measure(mode) {
  const db = await VantaDb.connect(":memory:");
  const asTyped = mode === "typed";

  // Pre-build request chunks outside timers so only boundary crossing is timed.
  const chunks = [];
  for (let start = 0; start < baseRecords.length; start += BATCH) {
    const chunk = baseRecords.slice(start, start + BATCH).map((r) => ({ ...r }));
    if (asTyped) {
      chunks.push({ records: chunk, vecs: typedVectors.slice(start, start + BATCH) });
    } else {
      const vecChunk = plainVectors.slice(start, start + BATCH);
      for (let i = 0; i < chunk.length; i++) chunk[i].vector = vecChunk[i];
      chunks.push({ records: chunk, vecs: undefined });
    }
  }

  maybeGc();
  const memBeforePut = process.memoryUsage();
  const putSamples = [];
  let peakHeapDeltaPut = 0;
  let peakExtDeltaPut = 0;
  for (const c of chunks) {
    const t = performance.now();
    if (asTyped) await db.putBatch(c.records, c.vecs);
    else await db.putBatch(c.records);
    putSamples.push(performance.now() - t);
    const m = process.memoryUsage();
    peakHeapDeltaPut = Math.max(peakHeapDeltaPut, m.heapUsed - memBeforePut.heapUsed);
    peakExtDeltaPut = Math.max(peakExtDeltaPut, m.external - memBeforePut.external);
  }
  const memAfterPut = process.memoryUsage();
  maybeGc();

  const memBeforeSearch = process.memoryUsage();
  const searchSamples = [];
  let peakHeapDeltaSearch = 0;
  let peakExtDeltaSearch = 0;
  for (let i = 0; i < SEARCHES; i++) {
    const t = performance.now();
    if (asTyped) {
      await db.search(
        { namespace: "bench", query_vector: [0], top_k: 10 },
        undefined,
        typedQueries[i],
      );
    } else {
      await db.search({ namespace: "bench", query_vector: plainQueries[i], top_k: 10 }, undefined);
    }
    searchSamples.push(performance.now() - t);
    const m = process.memoryUsage();
    peakHeapDeltaSearch = Math.max(peakHeapDeltaSearch, m.heapUsed - memBeforeSearch.heapUsed);
    peakExtDeltaSearch = Math.max(peakExtDeltaSearch, m.external - memBeforeSearch.external);
  }

  await db.close();
  maybeGc();

  return {
    put_batch: stats(putSamples),
    search: stats(searchSamples),
    gc: {
      expose_gc: typeof globalThis.gc === "function",
      put_heap_delta_kb: toKB(memAfterPut.heapUsed - memBeforePut.heapUsed),
      put_peak_heap_delta_kb: toKB(peakHeapDeltaPut),
      put_peak_ext_delta_kb: toKB(peakExtDeltaPut),
      search_peak_heap_delta_kb: toKB(peakHeapDeltaSearch),
      search_peak_ext_delta_kb: toKB(peakExtDeltaSearch),
    },
  };
}

const plainRuns = [];
const typedRuns = [];
for (let r = 0; r < ROUNDS; r++) {
  const order = r % 2 === 0 ? ["plain", "typed"] : ["typed", "plain"];
  for (const mode of order) {
    const res = await measure(mode);
    if (mode === "plain") plainRuns.push(res);
    else typedRuns.push(res);
  }
}

const aggregate = (runs) => ({
  put_batch: {
    p50: median(runs.map((r) => r.put_batch.p50)),
    p95: median(runs.map((r) => r.put_batch.p95)),
    p99: median(runs.map((r) => r.put_batch.p99)),
  },
  search: {
    p50: median(runs.map((r) => r.search.p50)),
    p95: median(runs.map((r) => r.search.p95)),
    p99: median(runs.map((r) => r.search.p99)),
  },
  gc: {
    expose_gc: runs[0].gc.expose_gc,
    put_heap_delta_kb: median(runs.map((r) => r.gc.put_heap_delta_kb)),
    put_peak_heap_delta_kb: median(runs.map((r) => r.gc.put_peak_heap_delta_kb)),
    put_peak_ext_delta_kb: median(runs.map((r) => r.gc.put_peak_ext_delta_kb)),
    search_peak_heap_delta_kb: median(runs.map((r) => r.gc.search_peak_heap_delta_kb)),
    search_peak_ext_delta_kb: median(runs.map((r) => r.gc.search_peak_ext_delta_kb)),
  },
});

const plain = aggregate(plainRuns);
const typed = aggregate(typedRuns);

const row = (op, a, b) => {
  const delta = ((b.p50 - a.p50) / a.p50) * 100;
  const sign = delta < 0 ? "" : "+";
  console.log(
    `${op.padEnd(11)} p50 ${String(a.p50).padStart(8)}ms -> ${String(b.p50).padStart(8)}ms  ` +
      `(${sign}${delta.toFixed(1)}%)   p95 ${a.p95} -> ${b.p95}   p99 ${a.p99} -> ${b.p99}`,
  );
};

console.log(
  `\nEGO-13 typed vectors (alternating ${ROUNDS} rounds, expose-gc=${plain.gc.expose_gc}): ` +
    `${RECORDS} records, ${DIM}d, ${SEARCHES} searches, batch ${BATCH}`,
);
console.log("plain = number[] (serde)   typed = Float32Array (bulk copy, pre-allocated)\n");
row("put_batch", plain.put_batch, typed.put_batch);
row("search", plain.search, typed.search);
console.log(
  `\nGC / heap delta (median KB): put_peak_heap ${plain.gc.put_peak_heap_delta_kb} -> ${typed.gc.put_peak_heap_delta_kb}, ` +
    `search_peak_heap ${plain.gc.search_peak_heap_delta_kb} -> ${typed.gc.search_peak_heap_delta_kb}`,
);
console.log(
  `External delta (median KB):  put_peak_ext  ${plain.gc.put_peak_ext_delta_kb} -> ${typed.gc.put_peak_ext_delta_kb}, ` +
    `search_peak_ext  ${plain.gc.search_peak_ext_delta_kb} -> ${typed.gc.search_peak_ext_delta_kb}\n`,
);
console.log(
  JSON.stringify({
    records: RECORDS,
    dim: DIM,
    searches: SEARCHES,
    rounds: ROUNDS,
    plain,
    typed,
  }),
);
