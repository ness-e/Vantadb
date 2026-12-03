#!/usr/bin/env node
/**
 * check-api-delta.mjs — FIND-967 (2026-12-03)
 *
 * WHY THIS EXISTS
 * `public-api-golden` runs on `develop` (FIND-925) and costs ~2.8 min. But it
 * only compares the committed golden against the generated one: if the
 * contributor regenerates `tests/api/public-api.txt`, the gate goes GREEN and
 * nobody is told **what actually changed**. The information was already on
 * disk — `git diff` of the golden — and no step classified it. Measured on PR
 * #295: 14 breaking classes (a removed `mod vantadb::engine`, dropped auto
 * traits, `#[doc(hidden)]` fields) discovered only when the PR reached `main`,
 * 1 193 commits later.
 *
 * WHAT IT DOES
 * Reads the diff of `tests/api/public-api.txt` for this range and separates
 *   - REMOVED  lines with no equivalent added line  -> breaking, named
 *   - ADDED    lines with no equivalent removed one -> additive
 * "Equivalent" is the same line with the indentation normalised, so a
 * reordering or a whitespace change is not reported as a removal.
 *
 * EXIT CODES
 *   0  no breaking deltas, or breaking deltas reported as information
 *   1  breaking deltas AND --strict was passed
 *   2  could not evaluate (no git, no base, golden missing) — never a pass
 *
 * It is deliberately informational by default: `develop` should WARN, not
 * block, because a breaking change there is normal pre-release work. `main`
 * gets the blocking verdict from `Semver Checks`.
 */
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const GOLDEN = "tests/api/public-api.txt";

function git(args) {
  return execFileSync("git", args, {
    cwd: ROOT,
    encoding: "utf8",
    stdio: ["ignore", "pipe", "ignore"],
  });
}

/** Normalise a golden line so ordering/indent are not read as removals. */
export function norm(line) {
  return line.body.replace(/\s+/g, " ").trim();
}

/** Parse `git diff --unified=0` into removed/added line bodies. */
export function parseDiff(diffText) {
  const removed = [];
  const added = [];
  for (const raw of String(diffText).split("\n")) {
    if (raw.startsWith("---") || raw.startsWith("+++")) continue;
    if (raw.startsWith("-")) removed.push({ body: raw.slice(1) });
    else if (raw.startsWith("+")) added.push({ body: raw.slice(1) });
  }
  return { removed, added };
}

/**
 * The whole rule, pure, so --self-test runs the real decision path.
 * @returns {{ breaking: string[], additive: string[] }}
 */
export function classify({ removed, added }) {
  const addedKeys = new Map();
  for (const a of added) {
    const k = norm(a);
    addedKeys.set(k, (addedKeys.get(k) ?? 0) + 1);
  }
  const removedKeys = new Map();
  for (const r of removed) {
    const k = norm(r);
    removedKeys.set(k, (removedKeys.get(k) ?? 0) + 1);
  }
  const breaking = [];
  const additive = [];
  for (const r of removed) {
    const k = norm(r);
    if ((addedKeys.get(k) ?? 0) > 0) addedKeys.set(k, addedKeys.get(k) - 1);
    else breaking.push(k);
  }
  for (const a of added) {
    const k = norm(a);
    if ((removedKeys.get(k) ?? 0) > 0) removedKeys.set(k, removedKeys.get(k) - 1);
    else additive.push(k);
  }
  return { breaking, additive };
}

// ------------------------------------------------------------------- runtime

function resolveBase(explicit) {
  if (explicit) return explicit;
  for (const cand of ["origin/main", "origin/develop", "HEAD~1"]) {
    try {
      return git(["merge-base", cand, "HEAD"]).trim();
    } catch {
      /* try the next candidate */
    }
  }
  return null;
}

function diffOf(base) {
  try {
    return git(["diff", "--unified=0", base, "--", GOLDEN]);
  } catch {
    return null;
  }
}

function selfTest() {
  const results = [];
  const t = (name, fn) => {
    try {
      fn();
      results.push({ name, ok: true });
    } catch (e) {
      results.push({ name, ok: false, error: e.message });
    }
  };

  t("parseDiff ignores the ---/+++ headers", () => {
    const { removed, added } = parseDiff("--- a/x\n+++ b/x\n-gone\n+new\n");
    if (removed.length !== 1 || added.length !== 1) throw new Error("header leaked");
  });

  t("a pure removal is breaking and is named", () => {
    const r = classify({ removed: [{ body: "pub mod vantadb::engine" }], added: [] });
    if (r.breaking.length !== 1) throw new Error("removal not reported");
    if (!r.breaking[0].includes("engine")) throw new Error("removal not named");
  });

  t("a pure addition is additive, not breaking", () => {
    const r = classify({ removed: [], added: [{ body: "pub fn vantadb::new_thing()" }] });
    if (r.breaking.length !== 0) throw new Error("addition read as breaking");
    if (r.additive.length !== 1) throw new Error("addition not reported");
  });

  t("indentation-only churn is NOT a removal", () => {
    const r = classify({
      removed: [{ body: "  pub fn vantadb::f()" }],
      added: [{ body: "pub fn vantadb::f()" }],
    });
    if (r.breaking.length !== 0) throw new Error("whitespace became breaking");
  });

  t("the real PR #295 shape: changed signature is breaking", () => {
    const r = classify({
      removed: [
        {
          body: "pub fn vantadb::cli_handlers::mcp_init::inject_mcp_config(&str, &str, core::option::Option<&str>) -> R",
        },
      ],
      added: [
        {
          body: "pub fn vantadb::cli_handlers::mcp_init::inject_mcp_config(&str, &str, &std::path::Path, core::option::Option<&str>) -> R",
        },
      ],
    });
    if (r.breaking.length !== 1) throw new Error("signature change not reported");
  });

  t("a swap keeps the counts honest (one in, one out)", () => {
    const r = classify({
      removed: [{ body: "a" }, { body: "b" }],
      added: [{ body: "a2" }, { body: "b2" }],
    });
    if (r.breaking.length !== 2) throw new Error("swap not reported");
  });

  const failed = results.filter((x) => !x.ok);
  for (const x of results) {
    console.log(`${x.ok ? "ok  " : "FAIL"} ${x.name}${x.ok ? "" : ` — ${x.error}`}`);
  }
  console.log(`\n${results.length - failed.length}/${results.length} assertions passed`);
  return failed.length === 0 ? 0 : 1;
}

function main() {
  const args = process.argv.slice(2);
  if (args.includes("--self-test")) return selfTest();

  const strict = args.includes("--strict");
  const baseIdx = args.indexOf("--base");
  const explicitBase = baseIdx >= 0 ? args[baseIdx + 1] : null;

  let golden;
  try {
    golden = readFileSync(join(ROOT, GOLDEN), "utf8");
  } catch {
    console.error(`CANNOT EVALUATE: ${GOLDEN} is missing.`);
    return 2;
  }
  if (!golden.trim()) {
    console.error(`CANNOT EVALUATE: ${GOLDEN} is empty.`);
    return 2;
  }

  const base = resolveBase(explicitBase);
  if (!base) {
    console.error("CANNOT EVALUATE: no git base (origin/main, origin/develop, HEAD~1 all failed).");
    return 2;
  }
  const diff = diffOf(base);
  if (diff == null) {
    console.error(`CANNOT EVALUATE: git diff failed for base ${base}.`);
    return 2;
  }
  if (!diff.trim()) {
    console.log(`OK: ${GOLDEN} did not change since ${base.slice(0, 9)} (no surface delta).`);
    return 0;
  }

  const { breaking, additive } = classify(parseDiff(diff));
  console.log(
    `API DELTA vs ${base.slice(0, 9)} — ${breaking.length} breaking, ${additive.length} additive`,
  );
  if (breaking.length) {
    console.log("\nBREAKING (a published consumer could stop compiling):");
    for (const b of breaking.slice(0, 40)) console.log(`  - ${b}`);
    if (breaking.length > 40) console.log(`  ... and ${breaking.length - 40} more`);
    console.log("\nRegister each in docs/api/COMPATIBILITY.md with its migration note, or fix it.");
  }
  if (additive.length) {
    console.log("\nADDITIVE:");
    for (const a of additive.slice(0, 20)) console.log(`  + ${a}`);
    if (additive.length > 20) console.log(`  ... and ${additive.length - 20} more`);
  }
  if (breaking.length && strict) return 1;
  return 0;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  process.exit(main());
}
