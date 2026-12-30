#!/usr/bin/env node
// Bindings parity gate (JS-01L, decision D4 of ADR-0068; extended to Python in FIND-1136).
//
// The four binding surfaces (wasm binding, native Node binding, TS facade, and
// Python PyO3 stub) drift silently: docs counted 55 wasm methods when the .d.ts
// had 67, and BINDINGS_PARITY.md omitted Python entirely. This script extracts
// the method sets from the committed declaration sources and compares them
// against a committed snapshot (docs/api/bindings-parity.json). A change that
// is not reflected in the snapshot fails, so a drift is a review decision,
// never an accident.
//
// Usage:
//   node dev-tools/check-bindings-parity.mjs              # gate (exit 1 on drift)
//   node dev-tools/check-bindings-parity.mjs --update     # rewrite the snapshot
//   node dev-tools/check-bindings-parity.mjs --json       # machine output
//   node dev-tools/check-bindings-parity.mjs --self-test  # parser/drift unit checks
import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

// Repo root from the script location, not cwd: the gate runs from the repo
// root in CI but also from `vantadb/ts/` (and from the pre-commit hook).
const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const SNAPSHOT = join(ROOT, "docs/api/bindings-parity.json");
const PYTHON_STUB = "vantadb-python/vantadb_py/vantadb_py.pyi";

const SURFACES = {
  wasm: [{ file: "vantadb/wasm/src/vantadb_wasm.d.ts", cls: "Client", parser: "dts" }],
  native: [{ file: "vantadb/native/index.d.ts", cls: "VantaDb", parser: "dts" }],
  ts: [
    { file: "vantadb/ts/src/vantadb.ts", cls: "Client", parser: "dts" },
    { file: "vantadb/ts/src/native.ts", cls: "NativeVantaDB", parser: "dts" },
    { file: "vantadb/ts/src/client.ts", cls: "Client", parser: "dts" },
  ],
  python: [
    { file: PYTHON_STUB, cls: "Client", parser: "pyi" },
    { file: PYTHON_STUB, cls: "MemoryClient", parser: "pyi" },
    { file: PYTHON_STUB, cls: "GraphClient", parser: "pyi" },
    { file: PYTHON_STUB, cls: "SystemClient", parser: "pyi" },
    { file: PYTHON_STUB, cls: "WikiClient", parser: "pyi" },
  ],
};

/** Method names declared in `class <cls>` of JS/TS/d.ts `text`, skipping comments. */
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

/** Public method/property names declared in `class <cls>` of a Python `.pyi` stub. */
function pyiMethodsOf(text, cls) {
  const start = text.search(new RegExp(`^class\\s+${cls}\\b`, "m"));
  if (start < 0) throw new Error(`class ${cls} not found in pyi stub`);
  const lines = text.slice(start).split("\n");
  const out = new Set();
  let isProperty = false;
  for (let i = 1; i < lines.length; i++) {
    const line = lines[i].replace(/\r$/, "");
    if (/^(?:class|def)\s+/.test(line) || /^[A-Za-z_][A-Za-z0-9_]*\s*:/.test(line)) break;
    const trimmed = line.trim();
    if (trimmed === "@property") {
      isProperty = true;
      continue;
    }
    if (trimmed.startsWith("@")) {
      isProperty = false;
      continue;
    }
    const m = line.match(/^ {4}(?:async\s+)?def\s+([A-Za-z_][A-Za-z0-9_]*)\s*\(/);
    if (m) {
      if (!m[1].startsWith("_")) out.add(isProperty ? `get ${m[1]}` : m[1]);
      isProperty = false;
    }
  }
  return [...out].sort();
}

function computeDrift(expected, current, surfaces) {
  const diffs = [];
  for (const surface of surfaces) {
    const before = new Set(expected[surface] ?? []);
    const after = new Set(current[surface] ?? []);
    const added = [...after].filter((x) => !before.has(x)).sort();
    const removed = [...before].filter((x) => !after.has(x)).sort();
    if (added.length || removed.length) diffs.push({ surface, added, removed });
  }
  return diffs;
}

function runSelfTest() {
  const dtsSample = [
    "export declare class Demo {",
    "  constructor(path: string);",
    "  // commentedOut(): void;",
    "  static open(path: string): Demo;",
    "  async put(k: string): Promise<void>;",
    "  get memory(): MemoryView;",
    "}",
  ].join("\n");
  assert.deepEqual(methodsOf(dtsSample, "Demo"), ["get memory", "open", "put"]);

  const pyiSample = [
    "class Demo:",
    '    """Docstring."""',
    "    def __init__(self, path: str) -> None: ...",
    "    @staticmethod",
    "    def memory_node_id(ns: str, key: str) -> int: ...",
    "    def put(self, ns: str, key: str) -> None: ...",
    "    @property",
    "    def memory(self) -> MemoryClient: ...",
    "class Other:",
    "    def should_not_leak(self) -> None: ...",
  ].join("\n");
  assert.deepEqual(pyiMethodsOf(pyiSample, "Demo"), ["get memory", "memory_node_id", "put"]);
  assert.deepEqual(pyiMethodsOf(pyiSample, "Other"), ["should_not_leak"]);

  const drift = computeDrift({ python: ["a", "b"] }, { python: ["b", "c"] }, ["python"]);
  assert.deepEqual(drift, [{ surface: "python", added: ["c"], removed: ["a"] }]);
  assert.deepEqual(computeDrift({ python: ["a"] }, { python: ["a"] }, ["python"]), []);
  console.log("check-bindings-parity self-test: ok");
}

function collect() {
  const result = {};
  for (const [surface, sources] of Object.entries(SURFACES)) {
    const set = new Set();
    for (const { file, cls, parser } of sources) {
      const text = readFileSync(join(ROOT, file), "utf8");
      const members = parser === "pyi" ? pyiMethodsOf(text, cls) : methodsOf(text, cls);
      for (const m of members) set.add(m);
    }
    result[surface] = [...set].sort();
  }
  return result;
}

if (process.argv.includes("--self-test")) {
  runSelfTest();
  process.exit(0);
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

const diffs = computeDrift(expected, current, Object.keys(SURFACES));
for (const { surface, added, removed } of diffs) {
  console.log(`DRIFT ${surface}: +${added.length} -${removed.length}`);
  for (const a of added) console.log(`  + ${a}`);
  for (const r of removed) console.log(`  - ${r}`);
}

if (diffs.length > 0) {
  console.log("\nthe public JS/Python surface changed: update docs/api/BINDINGS_PARITY.md and run");
  console.log("  node dev-tools/check-bindings-parity.mjs --update");
  process.exit(1);
}
console.log(
  `bindings parity: ok (${Object.entries(current)
    .map(([s, m]) => `${s} ${m.length}`)
    .join(" · ")})`,
);
