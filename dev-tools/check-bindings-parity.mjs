#!/usr/bin/env node
// Bindings parity gate (JS-01L, decision D4 of ADR-0068).
//
// The three JS surfaces (wasm binding, native binding, TS facade) drift
// silently: docs counted 55 wasm methods when the .d.ts had 67. This script
// extracts the method sets from the real sources and compares them against a
// committed snapshot (docs/api/bindings-parity.json). A change that is not
// reflected in the snapshot fails, so a drift is a review decision, never an
// accident.
//
// Usage:
//   node dev-tools/check-bindings-parity.mjs           # gate (exit 1 on drift)
//   node dev-tools/check-bindings-parity.mjs --update  # rewrite the snapshot
//   node dev-tools/check-bindings-parity.mjs --json    # machine output
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

// Repo root from the script location, not cwd: the gate runs from the repo
// root in CI but also from `vantadb/ts/` (and from the pre-commit hook).
const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const SNAPSHOT = join(ROOT, "docs/api/bindings-parity.json");

const SURFACES = {
  wasm: [{ file: "vantadb/wasm/src/vantadb_wasm.d.ts", cls: "Client" }],
  native: [{ file: "vantadb/native/index.d.ts", cls: "VantaDb" }],
  ts: [
    { file: "vantadb/ts/src/vantadb.ts", cls: "Client" },
    { file: "vantadb/ts/src/native.ts", cls: "NativeVantaDB" },
    { file: "vantadb/ts/src/client.ts", cls: "Client" },
  ],
};

/** Method names declared in `class <cls>` of `text`, skipping comments. */
function methodsOf(text, cls) {
  const start = text.search(
    new RegExp(`(?:export\\s+(?:declare\\s+)?class|^class)\\s+${cls}\\b`, "m"),
  );
  if (start < 0) throw new Error(`class ${cls} not found`);
  const body = text.slice(start).split("\n");
  const out = new Set();
  let depth = 0;
  for (const raw of body) {
    const line = raw.replace(/\r$/, "");
    const trimmed = line.trim();
    if (trimmed.startsWith("//") || trimmed.startsWith("*") || trimmed.startsWith("/*")) {
      depth += (line.match(/\{/g) || []).length - (line.match(/\}/g) || []).length;
      continue;
    }
    if (depth === 1) {
      const m = line.match(/^ {2}(?:static\s+)?(?:async\s+)?([A-Za-z_][A-Za-z0-9_]*)\s*[<(]/);
      if (m && !["constructor", "if", "for", "while", "switch", "return"].includes(m[1]))
        out.add(m[1]);
      const g = line.match(/^ {2}(?:static\s+)?get\s+([A-Za-z_][A-Za-z0-9_]*)/);
      if (g) out.add(`get ${g[1]}`);
    }
    depth += (line.match(/\{/g) || []).length - (line.match(/\}/g) || []).length;
    if (depth === 0 && out.size > 0) break;
  }
  return [...out].sort();
}

function collect() {
  const result = {};
  for (const [surface, sources] of Object.entries(SURFACES)) {
    const set = new Set();
    for (const { file, cls } of sources) {
      const text = readFileSync(join(ROOT, file), "utf8");
      for (const m of methodsOf(text, cls)) set.add(m);
    }
    result[surface] = [...set].sort();
  }
  return result;
}

const current = collect();
const json = process.argv.includes("--json");
const update = process.argv.includes("--update");

if (update) {
  writeFileSync(SNAPSHOT, JSON.stringify(current, null, 2) + "\n");
  console.log(`updated ${SNAPSHOT}`);
  for (const [s, m] of Object.entries(current)) console.log(`  ${s}: ${m.length} members`);
  process.exit(0);
}

let expected;
try {
  expected = JSON.parse(readFileSync(SNAPSHOT, "utf8"));
} catch (e) {
  console.error(`no snapshot at ${SNAPSHOT} (run with --update once): ${e.message}`);
  process.exit(1);
}

if (json) {
  console.log(JSON.stringify(current, null, 2));
}

let drift = 0;
for (const surface of Object.keys(SURFACES)) {
  const before = new Set(expected[surface] ?? []);
  const after = new Set(current[surface] ?? []);
  const added = [...after].filter((x) => !before.has(x)).sort();
  const removed = [...before].filter((x) => !after.has(x)).sort();
  if (added.length || removed.length) {
    drift++;
    console.log(`DRIFT ${surface}: +${added.length} -${removed.length}`);
    for (const a of added) console.log(`  + ${a}`);
    for (const r of removed) console.log(`  - ${r}`);
  }
}

if (drift > 0) {
  console.log("\nthe public JS surface changed: update docs/api/BINDINGS_PARITY.md and run");
  console.log("  node dev-tools/check-bindings-parity.mjs --update");
  process.exit(1);
}
console.log(
  `bindings parity: ok (${Object.entries(current)
    .map(([s, m]) => `${s} ${m.length}`)
    .join(" · ")})`,
);
