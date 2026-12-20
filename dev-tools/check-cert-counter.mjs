#!/usr/bin/env node
/**
 * CERT population counter contract - FIND-791.
 *
 * `snapshot-certification.yml` gates every phase on `listed == executed`
 * (FIND-768) and treats "listed but nothing executed" as red. That decision
 * lives inside the big `run:` block of the phase step, which cannot grow a
 * unit test of its own: actionlint's embedded shellcheck stops returning on
 * that block as soon as it gains one statement (FIND-785, ceiling recorded in
 * the file). A guard without a test can regress silently - the original bug
 * (a counter that read 0 of 42 on rendered text, FIND-785) went unnoticed
 * precisely because nothing asserted what the counter must say.
 *
 * This gate reads the REAL code out of the workflow and executes it with
 * fixtures, so the test cannot drift from the thing it tests:
 *
 *   case "$listed" in ... esac                     (derives `measurement`)
 *   if [[ -f "$report" ]]; then ... fi              (the whole counting block:
 *                                                   cp + grep executed, the
 *                                                   counted/unmeasured decision,
 *                                                   the no-fresh-report guard)
 *   if [[ "$listed" -ne "$executed" ]]; then ... fi (step 08's own copy)
 *   listed=$(jq ...)                               (the population derivation)
 *
 * Fixtures (expected exit of the phase, JUnit file with N `<testcase`):
 *   listed=42 junit=0   scoped  -> red   (the case this task names: listed>0, executed=0)
 *   listed=42 junit=42  scoped  -> green
 *   listed=42 junit=41  scoped  -> red
 *   listed=0  junit=0   scoped  -> red   (measurement=suspect, 0 executed)
 *   listed=x  junit=0   scoped  -> red   (measurement=unmeasured, 0 executed)
 *   listed=0  junit=5   scoped  -> green (suspect with something executed: warning)
 *   listed=x  junit=5   scoped  -> green (unmeasured with something executed: warning)
 *   listed=42 no report pre=0   -> red   (successful phase without a fresh JUnit)
 *   listed=42 no report pre=1   -> red   (the pre-existing failure is kept)
 *   listed=42 junit=42  full    -> green (coverage only feeds the -E selector)
 *
 * Step 08's probe (`if [[ "$listed" -ne "$executed" ]]`, its own copy of the
 * same invariant) runs the real block in a subshell and reads its exit code:
 *   9/9 -> 0 · 9/0 -> 1 · 0/0 -> 0 · 9/8 -> 1 · 5/9 -> 1
 *
 * The population probe runs the real `listed=$(jq ...)` against canned nextest
 * JSON: 42 matches -> '42' · 0 matches -> '0' · malformed -> ''. It needs jq
 * (the lane requires it); without jq it is SKIPPED, never silently green.
 *
 * Mutations (in memory, never on disk) prove the gate has teeth: each one must
 * flip at least one fixture's verdict, or this test is vacuous.
 *
 * Reachability is measured separately: because the counting block is executed
 * in isolation, a conditional WRAPPED around it in the workflow (`if false`,
 * `if [[ "$coverage" == "full" ]]`) would never appear in the extracted text -
 * the guard would be correct and never reached. The gate therefore measures the
 * block's nesting depth inside `run_phase` (must be 0) and proves that check by
 * feeding it a wrapped copy, which it must reject.
 *
 *   node dev-tools/check-cert-counter.mjs [workflow]
 *
 * Exit: 0 = contract holds, 1 = violation(s), 2 = environment/IO error (no bash).
 *
 * DELIBERATE CEILING (ponytail): it executes the extracted blocks with bash, so
 * it needs bash (present on ubuntu-latest and in git-bash/WSL); without bash it
 * exits 2 instead of pretending green. It depends on the anchors (`case
 * "$listed" in`, `elif [[ "$executed" -ne "$listed" ]]`, `if [[ "$listed" -ne
 * "$executed" ]]`): if one is reworded the extraction fails LOUDLY (exit 1) and
 * forces this gate to be updated together with the code it guards - which is
 * the point. It cannot see control flow that bypasses the guard without a
 * conditional wrapper (an early `return 0` inserted before it), a wrapper
 * around the `run_phase` CALL SITE (only the block's nesting inside the
 * function is measured), nor a regression in the parts of the step this gate
 * does not extract (the `run_phase` bookkeeping, `tee`, the exit-code plumbing).
 */
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const WORKFLOW = join(ROOT, ".github/workflows/snapshot-certification.yml");

const args = process.argv.slice(2);
const workflowPath = args[0] && !args[0].startsWith("--") ? resolve(args[0]) : WORKFLOW;

if (!existsSync(workflowPath)) {
  console.error(`cert-counter: cannot read ${workflowPath}`);
  process.exit(2);
}

const lines = readFileSync(workflowPath, "utf8").split(/\r?\n/);

// ── Extraction of the real code ───────────────────────────────────────────────

/** Index of the first line >= start where `open`'s nesting opened at `start` closes. */
function matchingEnd(start, open, close) {
  let depth = 0;
  for (let i = start; i < lines.length; i++) {
    depth += (lines[i].match(open) || []).length;
    depth -= (lines[i].match(close) || []).length;
    if (depth === 0) return i;
  }
  return -1;
}

function extract() {
  const caseStart = lines.findIndex((l) => /^\s*case "\$listed" in\s*$/.test(l));
  const caseEnd =
    caseStart < 0 ? -1 : lines.findIndex((l, i) => i > caseStart && /^\s*esac\s*$/.test(l));

  const countAnchor = lines.findIndex((l) =>
    /^\s*elif \[\[ "\$executed" -ne "\$listed" \]\]; then\s*$/.test(l),
  );
  let reportStart = -1;
  for (let i = countAnchor; i >= 0 && reportStart < 0; i--) {
    if (/^\s*if \[\[ -f "\$report" \]\]; then\s*$/.test(lines[i])) reportStart = i;
  }
  const reportEnd = reportStart < 0 ? -1 : matchingEnd(reportStart, /\bif\b/g, /\bfi\b/g);

  const step08Anchor = lines.findIndex((l) =>
    /^\s*if \[\[ "\$listed" -ne "\$executed" \]\]; then\s*$/.test(l),
  );
  const step08End = step08Anchor < 0 ? -1 : matchingEnd(step08Anchor, /\bif\b/g, /\bfi\b/g);

  const listedAnchor = lines.findIndex((l) => /^\s*listed=\$\(jq -r /.test(l));

  if (
    caseStart < 0 ||
    caseEnd < 0 ||
    reportStart < 0 ||
    reportEnd < 0 ||
    step08End < 0 ||
    listedAnchor < 0
  ) {
    console.error(
      `cert-counter: cannot extract the counter from ${workflowPath}\n` +
        `  case block: ${caseStart >= 0 && caseEnd >= 0 ? "found" : "MISSING"}\n` +
        `  counting block: ${reportStart >= 0 && reportEnd >= 0 ? "found" : "MISSING"}\n` +
        `  step 08 counter: ${step08Anchor >= 0 && step08End >= 0 ? "found" : "MISSING"}\n` +
        `  listed derivation: ${listedAnchor >= 0 ? "found" : "MISSING"}\n` +
        `  (anchors: 'case "$listed" in', 'elif [[ "$executed" -ne "$listed" ]]; then', 'if [[ "$listed" -ne "$executed" ]]; then', 'listed=$(jq -r ')`,
    );
    process.exit(1);
  }
  return {
    caseBlock: lines.slice(caseStart, caseEnd + 1).join("\n"),
    countBlock: lines.slice(reportStart, reportEnd + 1).join("\n"),
    step08Block: lines.slice(step08Anchor, step08End + 1).join("\n"),
    listedLine: lines[listedAnchor],
    reportStart,
  };
}

/**
 * The counting block is extracted in isolation, so a conditional WRAPPED around
 * it in the workflow (`if false; then`, `if [[ "$coverage" == "full" ]]; then`)
 * would never appear in the extracted text - the guard would be correct and
 * unreachable, and the fixtures would stay green. Measure the nesting depth of
 * the block inside `run_phase` instead: anything but 0 means a conditional
 * controls whether the guard runs at all.
 */
function wrapperAt(linesArr, reportStart) {
  const funcStart = linesArr.findIndex((l) => /^\s*run_phase\(\)\s*\{\s*$/.test(l));
  if (funcStart < 0 || reportStart < 0) return "run_phase() or the counting block not found";
  const code = (l) => l.replace(/#.*$/, ""); // this region has no `#` inside a string
  let depth = 0;
  for (let i = funcStart + 1; i < reportStart; i++) {
    depth += (code(linesArr[i]).match(/\b(if|case|while|for|until)\b/g) || []).length;
    depth -= (code(linesArr[i]).match(/\b(fi|esac|done)\b/g) || []).length;
  }
  return depth === 0
    ? null
    : `the counting block is nested ${depth} level(s) inside run_phase - a wrapper can disable the guard without changing the extracted text`;
}

// ── Fixtures and mutations ────────────────────────────────────────────────────

// junit: number of `<testcase` in the phase report, or null for "no report".
const FIXTURES = [
  {
    listed: "42",
    junit: 0,
    coverage: "scoped",
    pre: 0,
    expect: 1,
    why: "counted phase: listed>0 and executed=0 must be red",
  },
  { listed: "42", junit: 42, coverage: "scoped", pre: 0, expect: 0, why: "listed == executed" },
  { listed: "42", junit: 41, coverage: "scoped", pre: 0, expect: 1, why: "listed != executed" },
  {
    listed: "0",
    junit: 0,
    coverage: "scoped",
    pre: 0,
    expect: 1,
    why: "suspect measurement (listed=0) with 0 executed is red",
  },
  {
    listed: "x",
    junit: 0,
    coverage: "scoped",
    pre: 0,
    expect: 1,
    why: "unmeasured population with 0 executed is red",
  },
  {
    listed: "0",
    junit: 5,
    coverage: "scoped",
    pre: 0,
    expect: 0,
    why: "suspect measurement with something executed only warns",
  },
  {
    listed: "x",
    junit: 5,
    coverage: "scoped",
    pre: 0,
    expect: 0,
    why: "unmeasured population with something executed only warns",
  },
  {
    listed: "42",
    junit: null,
    coverage: "scoped",
    pre: 0,
    expect: 1,
    why: "a successful phase without a fresh JUnit report is red",
  },
  {
    listed: "42",
    junit: null,
    coverage: "scoped",
    pre: 1,
    expect: 1,
    why: "an existing failure is never turned green",
  },
  { listed: "42", junit: 42, coverage: "full", pre: 0, expect: 0, why: "coverage is not a gate" },
];

const STEP08_FIXTURES = [
  { listed: "9", executed: "9", expect: 0, why: "listed == executed" },
  { listed: "9", executed: "0", expect: 1, why: "listed but nothing executed is red" },
  { listed: "0", executed: "0", expect: 0, why: "nothing selected, nothing executed" },
  { listed: "9", executed: "8", expect: 1, why: "listed != executed is red" },
  { listed: "5", executed: "9", expect: 1, why: "executed > listed is a mismatch too" },
];

// The population itself (`listed=$(jq ...)`): the FIND-785 bug lived exactly
// here - a counter that could not see its population - so its derivation is
// probed against canned nextest JSON, not injected as a number.
const LISTED_FIXTURES = [
  { matches: 42, mismatches: 3, expect: "42", why: "only `matches` testcases count" },
  { matches: 0, mismatches: 5, expect: "0", why: "no match is a real 0, not empty" },
  { matches: 5, mismatches: 0, expect: "5", why: "all matches count" },
  { malformed: true, expect: "", why: "unreadable JSON leaves listed empty (unmeasured path)" },
];

const MUTATIONS = [
  {
    block: "countBlock",
    name: "counted branch: -ne -> -eq",
    from: 'elif [[ "$executed" -ne "$listed" ]]; then',
    to: 'elif [[ "$executed" -eq "$listed" ]]; then',
  },
  {
    block: "countBlock",
    name: "non-counted branch: -eq 0 -> -eq 999",
    from: 'if [[ "$executed" -eq 0 ]]; then',
    to: 'if [[ "$executed" -eq 999 ]]; then',
  },
  {
    block: "caseBlock",
    name: "case mapping: 0 -> counted instead of suspect",
    from: "0) measurement=suspect ;;",
    to: "0) measurement=counted ;;",
  },
  {
    block: "step08Block",
    name: "step 08: -ne -> -gt",
    from: 'if [[ "$listed" -ne "$executed" ]]; then',
    to: 'if [[ "$listed" -gt "$executed" ]]; then',
  },
  {
    block: "listedLine",
    name: "population: == matches -> != matches",
    from: '== "matches"',
    to: '!= "matches"',
  },
];

// ── Execution ────────────────────────────────────────────────────────────────

// The fixture JUnit reports are created INSIDE bash, in a bash-native temp dir:
// a Windows path from node (`C:\...`) is not a path bash's `cp`/`grep` can use
// when bash is WSL/git-bash, and the failure would quietly make every report
// case red (the very failure mode the gate exists to catch, in the gate).
const JUNIT_PRELUDE = [
  'out=$(mktemp -d) || { echo "cert-counter: mktemp failed" >&2; exit 2; }',
  "make_junit() {",
  '  : > "$2"',
  "  i=0",
  '  while [ "$i" -lt "$1" ]; do printf \'<testcase name="t%s"/>\\n\' "$i" >> "$2"; i=$((i+1)); done',
  "}",
  'for n in 0 1 5 8 9 41 42; do make_junit "$n" "$out/report-$n.xml"; done',
].join("\n");

function runPhaseTable({ caseBlock, countBlock }) {
  const script = [
    JUNIT_PRELUDE,
    "run_case() {",
    "  status=$4",
    "  listed_raw=$1",
    "  coverage=$3",
    '  phase="fixture"',
    '  if [ "$2" = none ]; then report="$out/absent.xml"; else report="$out/report-$2.xml"; fi',
    '  listed="$listed_raw"',
    caseBlock,
    // The counting block prints its own summary with `tee` (stdout + the
    // artifact). Redirect that stdout so each case emits exactly the status:
    // the artifact write still happens, the verdict stays the only output.
    "  {",
    countBlock,
    "  } >/dev/null",
    '  printf "%s\\n" "$status"',
    "}",
    ...FIXTURES.map(
      (f) => `run_case '${f.listed}' '${f.junit ?? "none"}' '${f.coverage}' '${f.pre}'`,
    ),
    'rm -rf "$out"',
  ].join("\n");
  return execBash(script);
}

function runStep08Table(step08Block) {
  const script = [
    "probe() {",
    "  (",
    "    status=0",
    "    listed=$1",
    "    executed=$2",
    step08Block,
    "    echo survived",
    "  ) 2>/dev/null",
    '  echo "rc=$?"',
    "}",
    ...STEP08_FIXTURES.map((f) => `probe '${f.listed}' '${f.executed}'`),
  ].join("\n");
  const linesOut = execBash(script).trim().split(/\r?\n/);
  // [{ rc }] one entry per probe: "survived" + "rc=0", or just "rc=1".
  const results = [];
  for (let i = 0; i < linesOut.length; i++) {
    if (linesOut[i] === "survived") continue;
    const m = linesOut[i].match(/^rc=(\d+)$/);
    results.push(m ? Number.parseInt(m[1], 10) : NaN);
  }
  return results;
}

function runListedProbe(listedLine) {
  const script = [
    "make_list() {",
    "  i=0; sep=''",
    '  printf \'{"rust-suites":{"s":{"testcases":{\'',
    '  while [ "$i" -lt "$1" ]; do printf \'%s"m%s":{"filter-match":{"status":"matches"}}\' "$sep" "$i"; sep=,; i=$((i+1)); done',
    "  i=0",
    '  while [ "$i" -lt "$2" ]; do printf \'%s"x%s":{"filter-match":{"status":"mismatch"}}\' "$sep" "$i"; sep=,; i=$((i+1)); done',
    "  printf '}}}}'",
    "}",
    "probe() {",
    "  (",
    "    out=$(mktemp -d); phase=p",
    '    if [ "$1" = malformed ]; then printf \'not json\' > "$out/$phase.listed.json"; else make_list "$2" "$3" > "$out/$phase.listed.json"; fi',
    listedLine,
    "    printf '<%s>\\n' \"$listed\"",
    '    rm -rf "$out"',
    "  )",
    "}",
    ...LISTED_FIXTURES.map((f) =>
      f.malformed ? "probe malformed 0 0" : `probe ok ${f.matches} ${f.mismatches}`,
    ),
  ].join("\n");
  return execBash(script)
    .trim()
    .split(/\r?\n/)
    .map((s) => s.replace(/^</, "").replace(/>$/, ""));
}

function execBash(script) {
  try {
    // stdin, not `-c`: the script is multi-line and full of shell metacharacters,
    // and a single argv element survives differently per platform (WSL/git-bash
    // mangle it on Windows). `bash -s` reads it verbatim everywhere.
    return execFileSync("bash", ["-s"], {
      input: script,
      encoding: "utf8",
      stdio: ["pipe", "pipe", "pipe"],
    });
  } catch (err) {
    if (err.code === "ENOENT") {
      console.error(
        "cert-counter: bash not found - cannot execute the counter (declared ceiling).",
      );
      process.exit(2);
    }
    console.error(`cert-counter: bash failed: ${err.message}`);
    process.exit(2);
  }
}

// The population probe runs the real `jq` expression, so it needs jq (the lane
// itself requires it: `command -v jq || exit 1`). Without it the probe is
// SKIPPED, never silently green: a dev box without jq does not turn into a FAIL.
const JQ_AVAILABLE =
  execBash("command -v jq >/dev/null 2>&1 && echo yes || echo no").trim() === "yes";

const parseStatuses = (out) =>
  out
    .trim()
    .split(/\r?\n/)
    .map((s) => Number.parseInt(s, 10));

const real = extract();
const phaseResults = parseStatuses(runPhaseTable(real));
const step08Results = runStep08Table(real.step08Block);
const listedResults = JQ_AVAILABLE ? runListedProbe(real.listedLine) : [];

let failed = 0;
FIXTURES.forEach((f, i) => {
  const ok = phaseResults[i] === f.expect;
  if (!ok) failed++;
  console.log(
    `${ok ? "ok  " : "FAIL"} listed=${f.listed} junit=${f.junit ?? "none"} coverage=${
      f.coverage
    } pre=${f.pre} -> ${phaseResults[i]} (expected ${f.expect}: ${f.why})`,
  );
});
STEP08_FIXTURES.forEach((f, i) => {
  const ok = step08Results[i] === f.expect;
  if (!ok) failed++;
  console.log(
    `${ok ? "ok  " : "FAIL"} step08 listed=${f.listed} executed=${f.executed} -> ${
      step08Results[i]
    } (expected ${f.expect}: ${f.why})`,
  );
});
const listedFixtures = JQ_AVAILABLE ? LISTED_FIXTURES : [];
listedFixtures.forEach((f, i) => {
  const ok = listedResults[i] === f.expect;
  if (!ok) failed++;
  const input = f.malformed ? "malformed json" : `matches=${f.matches} mismatches=${f.mismatches}`;
  console.log(
    `${ok ? "ok  " : "FAIL"} population ${input} -> '${listedResults[i]}' (expected '${
      f.expect
    }': ${f.why})`,
  );
});
if (!JQ_AVAILABLE) {
  console.log(
    "--   population probe skipped: jq not found (the lane requires jq; ubuntu has it) - 4 fixtures and 1 mutation omitted",
  );
}

// Reachability: the counting block must not sit inside a conditional of
// `run_phase` (see wrapperAt). Its own negative direction is the wrapped copy.
const wrapper = wrapperAt(lines, real.reportStart);
if (wrapper) {
  failed++;
  console.log(`FAIL reachability: ${wrapper}`);
} else {
  console.log("ok   reachability: the counting block is not nested inside a conditional");
}
const wrapped = [...lines];
wrapped.splice(real.reportStart, 0, '            if [[ "$coverage" == "full" ]]; then');
const wrappedStart = wrapped.findIndex(
  (l, i) => i >= real.reportStart && /^\s*if \[\[ -f "\$report" \]\]; then\s*$/.test(l),
);
const wrapperDetected = wrapperAt(wrapped, wrappedStart) !== null;
if (!wrapperDetected) failed++;
console.log(
  `${
    wrapperDetected ? "ok  " : "FAIL"
  } wrapper check detected: a conditional inserted around the counting block`,
);

for (const m of MUTATIONS) {
  if (m.block === "listedLine" && !JQ_AVAILABLE) continue; // its probe did not run
  const original = real[m.block];
  const mutatedBlock = original.includes(m.from) ? original.replace(m.from, m.to) : null;
  if (mutatedBlock === null) {
    failed++;
    console.log(
      `FAIL mutation "${m.name}": anchor not found - the gate cannot prove its own teeth`,
    );
    continue;
  }
  let flipped = 0;
  if (m.block === "step08Block") {
    const results = runStep08Table(mutatedBlock);
    flipped = STEP08_FIXTURES.filter((f, i) => results[i] !== f.expect).length;
  } else if (m.block === "listedLine") {
    const results = runListedProbe(mutatedBlock);
    flipped = LISTED_FIXTURES.filter((f, i) => results[i] !== f.expect).length;
  } else {
    const results = parseStatuses(runPhaseTable({ ...real, [m.block]: mutatedBlock }));
    flipped = FIXTURES.filter((f, i) => results[i] !== f.expect).length;
  }
  const ok = flipped > 0;
  if (!ok) failed++;
  console.log(
    `${ok ? "ok  " : "FAIL"} mutation detected: ${m.name} (${flipped} fixture(s) flipped)`,
  );
}

// Control: a NO-OP mutation must flip nothing. If it does, the comparison is
// vacuous - a review found exactly that: the raw bash output (a string) was
// indexed as if it were the parsed results, so `results[i] !== expect` was
// always true and every mutation "flipped 10".
const noop = MUTATIONS[0].from;
const noopResults = parseStatuses(
  runPhaseTable({ ...real, countBlock: real.countBlock.replace(noop, noop) }),
);
const noopFlipped = FIXTURES.filter((f, i) => noopResults[i] !== f.expect).length;
if (noopFlipped !== 0) failed++;
console.log(
  `${
    noopFlipped === 0 ? "ok  " : "FAIL"
  } control: a no-op mutation flips nothing (${noopFlipped} flipped)`,
);

const total =
  FIXTURES.length +
  STEP08_FIXTURES.length +
  listedFixtures.length +
  MUTATIONS.filter((m) => JQ_AVAILABLE || m.block !== "listedLine").length +
  2 +
  1;
console.log(`\ncert-counter: ${total - failed}/${total}`);
process.exit(failed === 0 ? 0 : 1);
