#!/usr/bin/env node
// scripts/docs/check-storage-versions.mjs
//
// PURPOSE
//   Fail when the on-disk format version constants published in
//   `docs/api/STORAGE_FORMATS.md` diverge from the real Rust constants in
//   `src/wal.rs`, `src/storage/vfile.rs`, and `src/index/graph/types.rs`.
//
//   Checks BOTH:
//     1. The Plaintext / Encrypted cells in section `## 1.` (anchored regex)
//     2. The `pub const <NAME>: u16 = <N>;` lines in section `## 2.`
//   and requires every legacy encrypted constant defined in Rust to also be
//   declared with the matching value in section `## 2.`.
//
//   In Rust sources, comment lines (`//`, `///`, `//!`) are ignored.
//
// WHY THIS EXISTS
//   FIND-1157 found `docs/api/STORAGE_FORMATS.md` publishing WAL encrypted = 4
//   and VantaFile encrypted = 3 after FIND-586 bumped them to 5 and 4. A
//   hand-edited format table drifts silently on the next bump without a
//   mechanical doc <-> constant check.
//
// WHERE IT RUNS
//   Locally:  node scripts/docs/check-storage-versions.mjs [--json] [--self-test]
//   CI:       handoff to FIND-1169 (`.github/workflows/docs-gates.yml`)
//
// EXIT CODES
//   0 = doc matches every Rust constant
//   1 = GATE FAILED - mismatch or missing entry
//   2 = cannot evaluate (files unreadable) - NOT a pass

import { readFileSync, existsSync } from "node:fs";
import { join } from "node:path";

const ROOT = process.cwd();
const DOC_PATH = "docs/api/STORAGE_FORMATS.md";

const CONSTANTS = [
  { name: "WAL_FORMAT_VERSION", src: "src/wal.rs", tableRow: "WAL (", column: "plaintext" },
  {
    name: "WAL_ENCRYPTED_FORMAT_VERSION",
    src: "src/wal.rs",
    tableRow: "WAL (",
    column: "encrypted",
  },
  {
    name: "VFILE_VERSION",
    src: "src/storage/vfile.rs",
    tableRow: "VantaFile segments",
    column: "plaintext",
  },
  {
    name: "VFILE_ENCRYPTED_VERSION",
    src: "src/storage/vfile.rs",
    tableRow: "VantaFile segments",
    column: "encrypted",
  },
  {
    name: "VECTOR_INDEX_VERSION",
    src: "src/index/graph/types.rs",
    tableRow: "HNSW index image",
    column: "plaintext",
  },
  {
    name: "VECTOR_INDEX_ENCRYPTED_VERSION",
    src: "src/index/graph/types.rs",
    tableRow: "HNSW index image",
    column: "encrypted",
  },
];

const LEGACY_CONSTANTS = [
  { name: "WAL_LEGACY_ENCRYPTED_FORMAT_VERSION", src: "src/wal.rs" },
  { name: "VFILE_LEGACY_ENCRYPTED_VERSION", src: "src/storage/vfile.rs" },
];

function read(rel) {
  const p = join(ROOT, rel);
  if (!existsSync(p)) return null;
  return readFileSync(p, "utf8");
}

function extractSection(docText, sectionPrefix) {
  const lines = docText.split(/\r?\n/);
  let inSection = false;
  const collected = [];
  for (const line of lines) {
    if (/^##\s+/.test(line)) {
      if (inSection) break;
      if (line.trim().startsWith(sectionPrefix)) {
        inSection = true;
        continue;
      }
    }
    if (inSection) collected.push(line);
  }
  return collected.join("\n");
}

function extractRustConst(srcText, name) {
  const re = new RegExp(`^\\s*pub\\s+const\\s+${name}\\s*:\\s*u16\\s*=\\s*(\\d+)\\s*;`);
  for (const line of srcText.split(/\r?\n/)) {
    const trimmed = line.trimStart();
    if (trimmed.startsWith("//")) continue;
    const m = line.match(re);
    if (m) return Number(m[1]);
  }
  return null;
}

function extractDocConst(section2Text, name) {
  const re = new RegExp(`^\\s*pub\\s+const\\s+${name}\\s*:\\s*u16\\s*=\\s*(\\d+)\\s*;`);
  for (const line of section2Text.split(/\r?\n/)) {
    const trimmed = line.trimStart();
    if (trimmed.startsWith("//")) continue;
    const m = line.match(re);
    if (m) return Number(m[1]);
  }
  return null;
}

function extractTableCell(section1Text, rowPrefix, column) {
  for (const line of section1Text.split(/\r?\n/)) {
    const trimmed = line.trim();
    if (!trimmed.startsWith("|") || !trimmed.includes(rowPrefix)) continue;
    const cells = trimmed.split("|").map((c) => c.trim());
    // Leading '|' yields cells[0] === "". Columns: 1=Artefact, 2=Plaintext, 3=Encrypted
    const raw = column === "plaintext" ? cells[2] : cells[3];
    if (!raw) return null;
    const m = raw.match(/^`?(\d+)`?$/);
    return m ? Number(m[1]) : null;
  }
  return null;
}

function evaluateTexts(docText, srcTexts) {
  const section1 = extractSection(docText, "## 1.");
  const section2 = extractSection(docText, "## 2.");
  const results = [];
  const mismatches = [];

  for (const spec of CONSTANTS) {
    const actual = extractRustConst(srcTexts[spec.src], spec.name);
    const docConst = extractDocConst(section2, spec.name);
    const docTable = extractTableCell(section1, spec.tableRow, spec.column);
    const ok = actual !== null && docConst === actual && docTable === actual;
    const entry = {
      name: spec.name,
      src: spec.src,
      kind: "canonical",
      actual,
      docConst,
      docTable,
      ok,
    };
    results.push(entry);
    if (!ok) mismatches.push(entry);
  }

  for (const spec of LEGACY_CONSTANTS) {
    const actual = extractRustConst(srcTexts[spec.src], spec.name);
    const docConst = extractDocConst(section2, spec.name);
    // Require legacy constants present in Rust to also be declared in §2.
    if (actual !== null || docConst !== null) {
      const ok = actual !== null && docConst === actual;
      const entry = {
        name: spec.name,
        src: spec.src,
        kind: "legacy",
        actual,
        docConst,
        docTable: null,
        ok,
      };
      results.push(entry);
      if (!ok) mismatches.push(entry);
    }
  }

  return { ok: mismatches.length === 0, results, mismatches };
}

function evaluate() {
  const docText = read(DOC_PATH);
  const srcPaths = [...new Set([...CONSTANTS, ...LEGACY_CONSTANTS].map((c) => c.src))];
  const problems = [];
  if (docText === null) problems.push({ file: DOC_PATH, reason: "unreadable" });

  const srcTexts = {};
  for (const rel of srcPaths) {
    const t = read(rel);
    if (t === null) problems.push({ file: rel, reason: "unreadable" });
    else srcTexts[rel] = t;
  }

  if (problems.length) {
    return { ok: false, claim: "unreadable", problems, results: [], mismatches: [] };
  }

  const evaluated = evaluateTexts(docText, srcTexts);
  return {
    ok: evaluated.ok,
    claim: evaluated.ok ? "consistent" : "drift",
    problems: [],
    results: evaluated.results,
    mismatches: evaluated.mismatches,
  };
}

function formatMismatch(m) {
  const tablePart = m.kind === "canonical" ? ` docTable=${m.docTable}` : "";
  return `  - ${m.name} (${m.src}): rust=${m.actual} docConst=${m.docConst}${tablePart}`;
}

function selfTest() {
  const fakeSrc = {
    "src/wal.rs": [
      "/// doc comment: pub const WAL_ENCRYPTED_FORMAT_VERSION: u16 = 99;",
      "pub const WAL_FORMAT_VERSION: u16 = 3;",
      "pub const WAL_ENCRYPTED_FORMAT_VERSION: u16 = 5;",
      "pub const WAL_LEGACY_ENCRYPTED_FORMAT_VERSION: u16 = 4;",
    ].join("\n"),
    "src/storage/vfile.rs": [
      "// pub const VFILE_ENCRYPTED_VERSION: u16 = 88;",
      "pub const VFILE_VERSION: u16 = 2;",
      "pub const VFILE_ENCRYPTED_VERSION: u16 = 4;",
      "pub const VFILE_LEGACY_ENCRYPTED_VERSION: u16 = 3;",
    ].join("\n"),
    "src/index/graph/types.rs": [
      "//! pub const VECTOR_INDEX_VERSION: u16 = 77;",
      "pub const VECTOR_INDEX_VERSION: u16 = 8;",
      "pub const VECTOR_INDEX_ENCRYPTED_VERSION: u16 = 9;",
    ].join("\n"),
  };

  const makeDoc = ({
    walEnc = 5,
    vfileEnc = 4,
    walTable = "`5`",
    vfileTable = "`4`",
    legacyWalLine = "pub const WAL_LEGACY_ENCRYPTED_FORMAT_VERSION: u16 = 4;",
    legacyVfileLine = "pub const VFILE_LEGACY_ENCRYPTED_VERSION: u16 = 3;",
    constSection = "## 2. The public constants",
  } = {}) =>
    [
      "## 1. The two variants of every format",
      `| WAL (\`data/vanta.wal\`) | \`3\` | ${walTable} | \`WAL_MAX_READABLE_VERSION\` |`,
      `| VantaFile segments (\`data/vstore_L{0..3}.vanta\`) | \`2\` | ${vfileTable} | \`VFILE_MAX_READABLE_VERSION\` |`,
      "| HNSW index image (`data/vector_index.bin`) | `8` | `9` | `VECTOR_INDEX_MAX_READABLE_VERSION` |",
      constSection,
      "pub const WAL_FORMAT_VERSION: u16 = 3;",
      `pub const WAL_ENCRYPTED_FORMAT_VERSION: u16 = ${walEnc};`,
      legacyWalLine,
      "pub const VFILE_VERSION: u16 = 2;",
      `pub const VFILE_ENCRYPTED_VERSION: u16 = ${vfileEnc};`,
      legacyVfileLine,
      "pub const VECTOR_INDEX_VERSION: u16 = 8;",
      "pub const VECTOR_INDEX_ENCRYPTED_VERSION: u16 = 9;",
      "## 3. Envelope",
    ].join("\n");

  const cases = [
    {
      label: "matching §1 table, §2 constants and legacy (ignores Rust comments)",
      doc: makeDoc(),
      expectOk: true,
    },
    { label: "stale WAL const (4 vs 5)", doc: makeDoc({ walEnc: 4 }), expectOk: false },
    {
      label: "stale VantaFile table (3 vs 4)",
      doc: makeDoc({ vfileTable: "`3`" }),
      expectOk: false,
    },
    {
      label: "unanchored table cell (`5` legacy `4`)",
      doc: makeDoc({ walTable: "`5` (legacy `4`)" }),
      expectOk: false,
    },
    { label: "unanchored table cell (v5)", doc: makeDoc({ walTable: "v5" }), expectOk: false },
    {
      label: "missing legacy WAL constant in §2",
      doc: makeDoc({ legacyWalLine: "" }),
      expectOk: false,
    },
    {
      label: "stale legacy VantaFile constant in §2",
      doc: makeDoc({ legacyVfileLine: "pub const VFILE_LEGACY_ENCRYPTED_VERSION: u16 = 2;" }),
      expectOk: false,
    },
    {
      label: "constants outside §2 section",
      doc: makeDoc({ constSection: "## 9. Notes" }),
      expectOk: false,
    },
    {
      label: "missing doc constants",
      doc: "## 1. Versions\n| WAL (x) | `3` | `5` |",
      expectOk: false,
    },
  ];

  let fail = 0;
  for (const c of cases) {
    const got = evaluateTexts(c.doc, fakeSrc).ok;
    if (got !== c.expectOk) {
      fail++;
      console.error(`  FAIL [${c.label}]: expected ok=${c.expectOk} got=${got}`);
    }
  }
  const missingTableMsg = formatMismatch({
    name: "WAL_ENCRYPTED_FORMAT_VERSION",
    src: "src/wal.rs",
    kind: "canonical",
    actual: 5,
    docConst: 5,
    docTable: null,
    ok: false,
  });
  if (!missingTableMsg.includes("docTable=null")) {
    fail++;
    console.error(`  FAIL [formatMismatch prints docTable=null]: got=${missingTableMsg}`);
  }
  console.log(`  self-test: ${cases.length + 1 - fail}/${cases.length + 1}`);
  return fail === 0;
}

const args = process.argv.slice(2);
if (args.includes("--self-test")) {
  process.exit(selfTest() ? 0 : 1);
}

const res = evaluate();

if (args.includes("--json")) {
  console.log(JSON.stringify(res, null, 2));
  process.exit(res.ok ? 0 : res.claim === "unreadable" ? 2 : 1);
}

if (res.ok) {
  console.log(
    `storage versions: OK (${res.results.length} constantes coinciden entre Rust y ${DOC_PATH})`,
  );
  process.exit(0);
}

if (res.claim === "unreadable") {
  console.error(
    "storage versions: GATE FAILED - no se pudo leer: " +
      res.problems.map((p) => p.file).join(", "),
  );
  process.exit(2);
}

console.error(`storage versions: GATE FAILED - drift entre código Rust y ${DOC_PATH}:`);
for (const m of res.mismatches) {
  console.error(formatMismatch(m));
}
process.exit(1);
