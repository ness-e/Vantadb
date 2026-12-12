#!/usr/bin/env node
// scripts/docs/check-packaging-versions.mjs
//
// PURPOSE
//   Every version declaration that a *distribution channel* publishes must agree
//   with the others and with the workspace. Today they are four files bumped by
//   hand (`Formula/`, `packaging/homebrew/`, `packaging/winget/`, `Cargo.toml`,
//   `vantadb/native/package.json`) and nothing compared them.
//
// WHY THIS EXISTS (onboarding review, 2026-12-02)
//   `packaging/homebrew/vantadb.rb` said `version "0.10.0"` while its four
//   `sha256` were, byte for byte, the v0.9.0 assets and the last release was
//   v0.9.0 — so the formula installed nothing: 4 of 4 URLs 404. The content was
//   0.9.0 with one hand-edited line. `packaging/winget/` carried a fabricated
//   `InstallerSha256` that matched no published asset. Neither file had a gate.
//
// WHAT IT COMPARES
//   - Homebrew formula `version` (`Formula/vantadb.rb` and
//     `packaging/homebrew/vantadb.rb`, both read when present)
//   - winget `PackageVersion` (only if the manifest exists — the channel may be
//     retired, and a retired channel is not drift)
//   - `[workspace.package] version` in `Cargo.toml`
//   - `version` in `vantadb/native/package.json`
//
//   FAIL  (exit 1): two sources that declare a version disagree with each other.
//   WARN  (exit 0): they agree but none matches the latest tag — the legitimate
//                   window between the release-plz bump and the tag, or a bump
//                   that forgot the tag. Visible, not fatal.
//   DEGRADED (exit 2): fewer than two sources declare a version, or a required
//                   manifest is unreadable. Not a pass.
//
// WHERE IT RUNS
//   Locally:  node scripts/docs/check-packaging-versions.mjs
//   CI:       .github/workflows/docs-gates.yml, job `packaging-and-cli-docs`
//             (checkout uses fetch-depth/fetch-tags so the tag is resolvable;
//             an unresolvable tag is a printed note, never a silent pass)

import { readFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { abs, ROOT } from "./lib.mjs";

// --------------------------------------------------------------------- policy

/**
 * `required: true` = its absence is a failure (the release train cannot ship
 * without it). `required: false` = the channel may be retired; absence is fine,
 * but a PRESENT file is still compared.
 *
 * `group` (2026-12-02): these manifests do NOT all describe the same thing.
 *   - `dev`     the version being DEVELOPED (`[workspace.package]`, npm)
 *   - `release` the LAST PUBLISHED release the packaging channels point at
 *     (Homebrew tarballs, winget installer URL + sha256)
 * While a release is in preparation `dev` is legitimately one release ahead of
 * `release`. Requiring all five to be equal made the gate impossible to satisfy
 * between the bump and the tag — and the tempting "fix" is to bump the
 * packaging manifests to a version with no assets, which is exactly the P0 this
 * gate exists to catch (a formula saying 0.10.0 with 0.9.0 hashes). So: equal
 * inside a group is a hard failure; a difference BETWEEN groups is a note.
 */
export const SOURCES = [
  {
    id: "homebrew-formula",
    path: "Formula/vantadb.rb",
    kind: "ruby",
    required: false,
    group: "release",
  },
  {
    id: "homebrew-packaging",
    path: "packaging/homebrew/vantadb.rb",
    kind: "ruby",
    required: false,
    group: "release",
  },
  {
    id: "winget",
    path: "packaging/winget/ness-e.VantaDB.yaml",
    kind: "winget",
    required: false,
    group: "release",
  },
  { id: "workspace", path: "Cargo.toml", kind: "cargo", required: true, group: "dev" },
  {
    id: "vantadb-node",
    path: "vantadb/native/package.json",
    kind: "npm",
    required: true,
    group: "dev",
  },
];

// -------------------------------------------------------------------- parsing

/** `version "0.9.0"` at the top level of a Homebrew formula (indented two spaces). */
export function parseRubyVersion(text) {
  const m = /^\s*version\s+"([^"]+)"/m.exec(String(text));
  return m ? m[1].trim() : null;
}

/** `PackageVersion: 0.9.0` in a winget manifest. */
export function parseWingetVersion(text) {
  const m = /^\s*PackageVersion:\s*(\S+)\s*$/m.exec(String(text));
  return m ? m[1].trim() : null;
}

/**
 * `[workspace.package] version = "X.Y.Z"`, scoped to its section so the dozens
 * of `version = ` lines elsewhere in the manifest can never leak in.
 * ponytail: same 10-line static parse as check-npm-versions.mjs; that module
 * exits at import time, so it cannot be reused as a library.
 */
export function parseCargoWorkspaceVersion(text) {
  const lines = String(text).split("\n");
  const start = lines.findIndex((l) => l.trim() === "[workspace.package]");
  if (start === -1) return null;
  for (let i = start + 1; i < lines.length; i++) {
    const line = lines[i].trim();
    if (line.startsWith("[")) break;
    const m = line.match(/^version\s*=\s*"([^"]+)"/);
    if (m) return m[1];
  }
  return null;
}

export function parseNpmVersion(text) {
  try {
    const v = JSON.parse(text)?.version;
    return typeof v === "string" && v.length ? v : null;
  } catch {
    return null;
  }
}

const PARSERS = {
  ruby: parseRubyVersion,
  winget: parseWingetVersion,
  cargo: parseCargoWorkspaceVersion,
  npm: parseNpmVersion,
};

/** `v0.9.0` and `0.9.0` are the same release; compare them that way. */
export function normalize(version) {
  return version == null ? null : String(version).trim().replace(/^v/i, "");
}

// ----------------------------------------------------------------------- gate

/**
 * The whole rule, pure, so --self-test runs the real decision path.
 *
 * @param {{ sources: Array<{id,path,version,required}>, tag: string|null }} input
 */
export function evaluate({ sources, tag }) {
  const rows = [];
  const failures = [];
  const notes = [];

  for (const s of sources) {
    rows.push({ ...s, norm: normalize(s.version) });
    if (s.version == null && s.required) {
      failures.push({
        path: s.path,
        message: `${s.path}: required manifest is missing or its version could not be read`,
      });
    }
  }

  const declared = rows.filter((r) => r.norm != null);
  if (declared.length < 2) {
    return {
      status: "degraded",
      rows,
      failures,
      notes,
      message:
        declared.length === 0
          ? "no source declares a version"
          : `only one source declares a version (${declared[0].path}) — nothing to compare`,
    };
  }

  // Compare INSIDE each group. Two manifests that describe the same artefact
  // disagreeing is the defect this gate exists for (a formula saying 0.10.0
  // with 0.9.0 hashes). A difference BETWEEN groups is expected while a release
  // is prepared, so it is a note.
  const byGroup = new Map();
  for (const r of declared) {
    const g = r.group || "dev";
    if (!byGroup.has(g)) byGroup.set(g, []);
    byGroup.get(g).push(r);
  }

  const agreedByGroup = new Map();
  for (const [g, rs] of byGroup) {
    const values = [...new Set(rs.map((r) => r.norm))];
    if (values.length > 1) {
      const detail = values
        .map(
          (v) =>
            `${v} (${rs
              .filter((r) => r.norm === v)
              .map((r) => r.id)
              .join(", ")})`,
        )
        .join(" vs ");
      failures.push({
        path: rs.map((r) => r.path).join(", "),
        message: `${g} manifests disagree: ${detail}`,
      });
    } else {
      agreedByGroup.set(g, values[0]);
    }
  }

  if (new Set([...agreedByGroup.values()]).size > 1) {
    notes.push(
      `release track differs from dev: ${[...agreedByGroup]
        .map(([g, v]) => `${g} ${v}`)
        .join(" vs ")}` +
        ` — expected while a release is prepared; the packaging manifests still describe the last` +
        ` published release, which must only move once its assets exist`,
    );
  }

  const agreed = agreedByGroup.size === 1 ? [...agreedByGroup.values()][0] : null;
  const devAgreed = agreedByGroup.get("dev") ?? agreed;
  if (devAgreed != null) {
    const tagNorm = normalize(tag);
    if (tagNorm == null) {
      notes.push("latest tag could not be resolved (shallow clone?) — tag comparison skipped");
    } else if (tagNorm !== devAgreed) {
      notes.push(
        `dev declares ${devAgreed}, latest tag v${tagNorm} — expected between the release-plz bump and ` +
          `the tag; if it persists, a manifest was bumped without a release (or the reverse)`,
      );
    }
  }

  return {
    status: failures.length ? "fail" : "pass",
    rows,
    failures,
    notes,
    agreed,
    agreedByGroup: Object.fromEntries(agreedByGroup),
    tag: normalize(tag),
  };
}

// ------------------------------------------------------------------- runtime

const USAGE = [
  "check-packaging-versions.mjs — Homebrew / winget / workspace / npm versions",
  "",
  "  (no flags)     gate: exit 1 when two declared versions disagree",
  "  --self-test    built-in assertions, synthetic manifests only",
  "",
  "exit: 0 ok (warnings may be printed) · 1 gate failed · 2 cannot evaluate (not a pass)",
].join("\n");

/** Latest tag, by the cheapest route that works locally AND in a shallow CI clone. */
export function latestTag() {
  const git = (args) =>
    execFileSync("git", args, { cwd: ROOT, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] });
  try {
    const t = git(["describe", "--tags", "--abbrev=0"]).trim();
    if (t) return t;
  } catch {
    /* no tags reachable in this clone */
  }
  try {
    const list = git(["tag", "--list", "v[0-9]*", "--sort=-v:refname"])
      .trim()
      .split("\n")
      .filter(Boolean);
    if (list.length) return list[0];
  } catch {
    /* not a git checkout */
  }
  return null;
}

function selfTest() {
  const results = [];
  const check = (name, fn) => {
    try {
      fn();
      results.push({ name, ok: true });
    } catch (e) {
      results.push({ name, ok: false, error: e.message });
    }
  };
  const assert = (cond, msg) => {
    if (!cond) throw new Error(msg);
  };

  const src = (id, path, version, required = false) => ({ id, path, version, required });
  const pick = (over, key, fallback) => (key in over ? over[key] : fallback);
  const base = (over = {}) => [
    src("homebrew-formula", "Formula/vantadb.rb", pick(over, "hb", "0.9.0")),
    src("winget", "packaging/winget/ness-e.VantaDB.yaml", pick(over, "wg", "0.9.0")),
    src("workspace", "Cargo.toml", pick(over, "ws", "0.9.0"), true),
    src("vantadb-node", "vantadb/native/package.json", pick(over, "npm", "0.9.0"), true),
  ];

  check('parse: ruby `version "0.9.0"`', () => {
    assert(parseRubyVersion('class V\n  version "0.9.0"\nend') === "0.9.0", "ruby version");
    assert(parseRubyVersion("class V\nend") === null, "absent -> null");
  });
  check("parse: winget `PackageVersion:`", () => {
    assert(
      parseWingetVersion("PackageIdentifier: x\nPackageVersion: 0.9.0\n") === "0.9.0",
      "winget",
    );
    assert(parseWingetVersion("PackageVersion:0.9.0") === "0.9.0", "no space after colon");
  });
  check("parse: cargo version is scoped to [workspace.package]", () => {
    const toml = '[package]\nversion = "9.9.9"\n\n[workspace.package]\nversion = "0.9.0"\n';
    assert(parseCargoWorkspaceVersion(toml) === "0.9.0", "section scoping");
    assert(parseCargoWorkspaceVersion('[package]\nversion = "1.0.0"\n') === null, "no section");
  });
  check("parse: npm package version", () => {
    assert(parseNpmVersion('{"version":"0.9.0"}') === "0.9.0", "npm");
    assert(parseNpmVersion("nope") === null, "invalid json");
  });
  check("normalize: v-prefix is not a difference", () => {
    assert(normalize("v0.9.0") === "0.9.0", "v0.9.0");
    assert(normalize(null) === null, "null");
  });

  check("gate: four sources in agreement PASS, no notes when the tag matches", () => {
    const r = evaluate({ sources: base(), tag: "v0.9.0" });
    assert(r.status === "pass", `status ${r.status}`);
    assert(r.notes.length === 0, `unexpected note: ${r.notes[0]}`);
  });
  check("gate: the real 2026-12-02 defect FAILS and names both sides", () => {
    const r = evaluate({ sources: base({ hb: "0.10.0" }), tag: "v0.9.0" });
    assert(r.status === "fail", `status ${r.status}`);
    const m = r.failures[0].message;
    assert(m.includes("0.10.0") && m.includes("0.9.0"), `message must carry both: ${m}`);
    assert(m.includes("homebrew-formula"), "must name the drifting source");
    assert(m.includes("workspace"), "must name the other side");
  });
  check("gate: a lone drift is still a failure (npm behind the workspace)", () => {
    const r = evaluate({ sources: base({ npm: "0.8.0" }), tag: "v0.9.0" });
    assert(r.status === "fail", "must fail");
  });
  check("gate: agreeing but behind the tag only WARNS", () => {
    const r = evaluate({
      sources: base({ hb: "0.10.0", wg: "0.10.0", ws: "0.10.0", npm: "0.10.0" }),
      tag: "v0.9.0",
    });
    assert(r.status === "pass", `status ${r.status}`);
    assert(r.notes.length === 1 && r.notes[0].includes("v0.9.0"), "expected one tag note");
  });
  check("gate: an unresolvable tag is a note, not a pass by silence", () => {
    const r = evaluate({ sources: base(), tag: null });
    assert(r.status === "pass", "still passes on agreement");
    assert(r.notes.length === 1 && r.notes[0].includes("could not be resolved"), "expected a note");
  });
  check("gate: a retired channel (absent file) is not drift", () => {
    const r = evaluate({ sources: base({ wg: null }), tag: "v0.9.0" });
    assert(r.status === "pass", `status ${r.status}`);
  });
  check("gate: a missing REQUIRED manifest fails", () => {
    const r = evaluate({ sources: base({ ws: null }), tag: "v0.9.0" });
    assert(r.status === "fail", `status ${r.status}`);
    assert(r.failures[0].message.includes("Cargo.toml"), "must name Cargo.toml");
  });
  check("gate: fewer than two declared versions DEGRADES (never a pass)", () => {
    const r = evaluate({
      sources: [src("workspace", "Cargo.toml", "0.9.0", true), src("winget", "w.yaml", null)],
      tag: "v0.9.0",
    });
    assert(r.status === "degraded", `status ${r.status}`);
  });

  const failed = results.filter((r) => !r.ok);
  for (const r of results) {
    console.log(`${r.ok ? "ok  " : "FAIL"}  ${r.name}${r.ok ? "" : `  -- ${r.error}`}`);
  }
  console.log(
    `\n${results.length - failed.length}/${results.length} assertions passed` +
      (failed.length ? ` — ${failed.length} FAILED` : ""),
  );
  return failed.length === 0;
}

function main() {
  const args = process.argv.slice(2);
  if (args.includes("--help")) {
    console.log(USAGE);
    return 0;
  }
  if (args.includes("--self-test")) return selfTest() ? 0 : 1;
  const unknown = args.filter((a) => a.startsWith("--"));
  if (unknown.length) {
    console.error(`unknown argument(s): ${unknown.join(", ")}\n`);
    console.error(USAGE);
    return 2;
  }

  const sources = SOURCES.map((s) => {
    let version = null;
    let present = true;
    try {
      version = PARSERS[s.kind](readFileSync(abs(s.path), "utf8"));
    } catch {
      present = false;
      version = null;
    }
    return { ...s, present, version };
  });

  const tag = latestTag();
  const result = evaluate({ sources, tag });
  const inCi = process.env.GITHUB_ACTIONS === "true";

  for (const r of result.rows) {
    const state = r.version == null ? (r.required ? "MISSING" : "absent ") : r.norm;
    const flag =
      r.norm != null && result.agreed != null && r.norm !== result.agreed ? "  <-- differs" : "";
    console.log(`${state.padEnd(8)} ${r.path}${flag}`);
  }
  console.log(`latest tag: ${result.tag == null ? "(unresolved)" : `v${result.tag}`}`);

  for (const n of result.notes) console.log(`note: ${n}`);

  if (result.status === "degraded") {
    console.error(`\nDEGRADED (exit 2): ${result.message}. This is NOT a pass.`);
    return 2;
  }
  if (result.status === "fail") {
    for (const f of result.failures) {
      if (inCi) console.log(`::error file=${f.path}::${f.message}`);
      else console.error(`\nGATE FAILED: ${f.message}`);
    }
    console.log(
      "\nHow to fix: one release is one version. Bump every declaring manifest in the SAME\n" +
        "commit — and refresh the Homebrew sha256 from the release sidecars, never by hand.\n" +
        "See docs/dev/workflow/PUBLISH.md.",
    );
    return 1;
  }

  const byGroup = result.agreedByGroup || {};
  const summary = Object.entries(byGroup)
    .map(([g, v]) => `${g} ${v}`)
    .join(" · ");
  console.log(
    `\nOK: ${summary || "(no group could be agreed)"} — each group is internally consistent.`,
  );
  return 0;
}

const isDirectRun =
  process.argv[1] && process.argv[1].replace(/\\/g, "/").endsWith("check-packaging-versions.mjs");
if (isDirectRun) process.exit(main());
