// EGO-13 bench: the *same* vectors, the *same* binding, two encodings.
//
// The claim under test is not "VantaDB got faster" but "sending the vector as a
// `Float32Array` costs less on the JS↔native boundary than sending it as a
// `number[]`". Same process, same payload, same code path in the engine — only
// the encoding changes, so the delta is the boundary cost (Regla 9/11: report
// p50/p95/p99 and the raw samples before drawing a conclusion).
//
//   node bench/bench-typed-vectors.mjs                 # 2000 records, 384d, 300 searches
//   node bench/bench-typed-vectors.mjs --records 500 --dim 128 --searches 50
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
const round = (n) => Math.round(n * 100) / 100;

async function measure(mode) {
  const db = await VantaDb.connect(":memory:");
  const asTyped = mode === "typed";

  // ---- putBatch ----
  const records = [];
  for (let i = 0; i < RECORDS; i++)
    records.push({ namespace: "bench", key: `k${i}`, payload: `doc ${i}` });
  const vectors = records.map(() => makeVector());

  const putSamples = [];
  for (let start = 0; start < records.length; start += BATCH) {
    const chunk = records.slice(start, start + BATCH).map((r) => ({ ...r }));
    const vecChunk = vectors.slice(start, start + BATCH);
    if (!asTyped) for (let i = 0; i < chunk.length; i++) chunk[i].vector = vecChunk[i];
    const t = performance.now();
    if (asTyped)
      await db.putBatch(
        chunk,
        vecChunk.map((v) => new Float32Array(v)),
      );
    else await db.putBatch(chunk);
    putSamples.push(performance.now() - t);
  }

  // ---- search ----
  const queries = [];
  for (let i = 0; i < SEARCHES; i++) queries.push(makeVector());
  const searchSamples = [];
  for (const q of queries) {
    const t = performance.now();
    if (asTyped)
      await db.search(
        { namespace: "bench", query_vector: [0], top_k: 10 },
        undefined,
        new Float32Array(q),
      );
    else await db.search({ namespace: "bench", query_vector: q, top_k: 10 }, undefined);
    searchSamples.push(performance.now() - t);
  }

  await db.close();
  return { put_batch: stats(putSamples), search: stats(searchSamples) };
}

const plain = await measure("plain");
const typed = await measure("typed");

const row = (op, a, b) => {
  const delta = ((b.p50 - a.p50) / a.p50) * 100;
  const sign = delta < 0 ? "" : "+";
  console.log(
    `${op.padEnd(11)} p50 ${String(a.p50).padStart(8)}ms -> ${String(b.p50).padStart(8)}ms  ` +
      `(${sign}${delta.toFixed(1)}%)   p95 ${a.p95} -> ${b.p95}   p99 ${a.p99} -> ${b.p99}`,
  );
};

console.log(
  `\nEGO-13 typed vectors: ${RECORDS} records, ${DIM}d, ${SEARCHES} searches, batch ${BATCH}`,
);
console.log("plain = number[] (before)   typed = Float32Array (after)\n");
row("put_batch", plain.put_batch, typed.put_batch);
row("search", plain.search, typed.search);
console.log("");
console.log(JSON.stringify({ records: RECORDS, dim: DIM, searches: SEARCHES, plain, typed }));
