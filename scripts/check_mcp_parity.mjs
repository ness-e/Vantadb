#!/usr/bin/env node
// FIND-459 / W3-06 — MCP tool-inventory parity gate.
//
// The MCP server's tool surface is DEFINED in Rust (`handle_tools_list()` plus
// the family `*_tool_definitions()`) and DESCRIBED in:
//   docs/api/MCP.md                           (the reference)
//   skills/vantadb-mcp/SKILL.md               (the skill agents load)
//   vantadb-mcp/src/config.rs                 (McpProfile doc comments)
//   skills/vantadb-mcp/scripts/test-mcp.py    (EXPECTED_TOOLS drift gate)
// These descriptions drifted (SKILL.md said "84 listed / 90 defined" while the
// code listed 88 of 103). This gate derives every number from the code and
// compares:
//   1. the NAME SETS, both directions, with a per-name diff;
//   2. the counts each document states (profile table, core/extended split,
//      "N listed / M defined", the dispatch universe).
//
// Static parse, node stdlib only (same approach as check_openapi_parity.mjs):
// the source shapes it relies on are pinned by --self-test, so a format change
// turns the gate red instead of silently parsing nothing.
//
// Exit 0: parity. Exit 1: one line per mismatch, with the code-derived value.

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

const TOOLS_RS = "vantadb-mcp/src/handlers/tools.rs";
const FAMILY_FILES = [
  "vantadb-mcp/src/skills.rs",
  "vantadb-mcp/src/code.rs",
  "vantadb-mcp/src/code_index.rs",
  "vantadb-mcp/src/wiki.rs",
  "vantadb-mcp/src/context.rs",
  "vantadb-mcp/src/dreams.rs",
  "vantadb-mcp/src/scenes.rs",
  "vantadb-mcp/src/threads.rs",
];
const MCP_MD = "docs/api/MCP.md";
const SKILL_MD = "skills/vantadb-mcp/SKILL.md";
const CONFIG_RS = "vantadb-mcp/src/config.rs";
const TEST_MCP_PY = "skills/vantadb-mcp/scripts/test-mcp.py";

// ── Source extraction ─────────────────────────────────────────────────────

/**
 * A tool definition is a JSON object key `"name": "<id>",` on its own line.
 * Schema *properties* called `name` are objects (`"name": { ... }`), so they
 * never match. Test fixtures that embed tool JSON do, which is why every
 * caller scopes to a function body first.
 *
 * Declared ceiling: a property written as a bare string on its own line
 * (`"name": "string",`) or a `"name":` split across lines is not told apart
 * from a tool key. Today every definition uses the object shape and the key on
 * one line; --self-test pins the object case, and a format change turns the
 * gate red rather than silently dropping a tool.
 */
const TOOL_NAME_LINE = /^\s*"name":\s*"([a-z][a-z0-9_]*)"\s*,?\s*$/;

/** Lines of a top-level Rust fn: from `fn <name>` to its `}` at column 0. */
export function rustFnLines(lines, fnName) {
  const start = lines.findIndex((l) => new RegExp(`\\bfn ${fnName}\\b`).test(l));
  if (start === -1) throw new Error(`rust: fn ${fnName} not found`);
  let end = start + 1;
  while (end < lines.length && lines[end] !== "}") end++;
  if (end === lines.length) throw new Error(`rust: fn ${fnName} has no closing brace at column 0`);
  return lines.slice(start, end + 1);
}

/** Tool names defined in a slice of Rust tool definitions. */
export function toolNames(lines) {
  const out = new Set();
  for (const line of lines) {
    const m = TOOL_NAME_LINE.exec(line);
    if (m) out.add(m[1]);
  }
  return out;
}

/** Union of every `*_tool_definitions()` fn in one family module. */
export function familyToolNames(text) {
  const lines = text.split(/\r?\n/);
  // Anchored to a `pub` declaration: a `fn test_code_tool_definitions()` with an
  // embedded JSON fixture must not contribute tools.
  const fns = [
    ...text.matchAll(/(?:^|\n)\s*pub(?:\(crate\))? fn (\w+_tool_definitions)\s*\(/g),
  ].map((m) => m[1]);
  if (fns.length === 0) throw new Error("family module: no pub *_tool_definitions function");
  const out = new Set();
  for (const fn of fns) for (const n of toolNames(rustFnLines(lines, fn))) out.add(n);
  return out;
}

/**
 * `let <name>_tools = [ "...", ... ];` arrays inside profile_allowed_tools().
 * `dev_tools` appears twice (the `Dev` arm and the `Full` arm): the second one
 * is keyed `dev#2`, and both arms rely on that order.
 */
export function profileArrays(lines) {
  const span = rustFnLines(lines, "profile_allowed_tools");
  const arrays = new Map();
  for (let i = 0; i < span.length; i++) {
    const m = span[i].match(/let (\w+)_tools = \[/);
    if (!m) continue;
    const names = [];
    for (let j = i; j < span.length; j++) {
      for (const q of span[j].matchAll(/"([a-z][a-z0-9_]*)"/g)) names.push(q[1]);
      if (span[j].includes("];")) break;
    }
    arrays.set(m[1] + (arrays.has(m[1]) ? "#2" : ""), new Set(names));
  }
  return arrays;
}

function need(arrays, key) {
  const v = arrays.get(key);
  if (!v) throw new Error(`profile_allowed_tools: no \`${key}_tools\` array`);
  return v;
}

function union(...sets) {
  return new Set(sets.flatMap((s) => [...s]));
}

/** The five profile sets, composed exactly as profile_allowed_tools() does. */
export function computeProfiles(arrays) {
  const memory = need(arrays, "memory");
  return {
    brain: need(arrays, "brain"),
    memory,
    agent: union(memory, need(arrays, "agent")),
    dev: union(memory, need(arrays, "dev")),
    full: union(
      memory,
      need(arrays, "dev#2"),
      need(arrays, "code"),
      need(arrays, "wiki"),
      need(arrays, "skill"),
      need(arrays, "thread"),
      need(arrays, "scene"),
      need(arrays, "context"),
      need(arrays, "dream"),
      need(arrays, "sync"),
    ),
  };
}

/** Names absorbed by a listed canonical tool (WIRE-02 / API-04). */
export function absorbedNames(lines) {
  const span = rustFnLines(lines, "absorbed_canonical");
  const out = new Set();
  for (const line of span) {
    const arrow = line.indexOf("=>");
    if (arrow === -1) continue;
    for (const q of line.slice(0, arrow).matchAll(/"([a-z][a-z0-9_]*)"/g)) out.add(q[1]);
  }
  return out;
}

// ── Document extraction ───────────────────────────────────────────────────

/** Lines between a heading matching startRe and the first line matching endRe. */
export function mdSection(lines, startRe, endRe) {
  const start = lines.findIndex((l) => startRe.test(l));
  if (start === -1) throw new Error(`doc: section ${startRe} not found`);
  for (let i = start + 1; i < lines.length; i++)
    if (endRe.test(lines[i])) return { lines: lines.slice(start, i), offset: start };
  throw new Error(`doc: section ${startRe} has no end ${endRe}`);
}

/** `| \`name\` | ...` table rows → Map(name → {line, text}), `line` file-relative. */
export function tableFirstCellNames(section, offset = 0) {
  const out = new Map();
  for (const [i, line] of section.entries()) {
    const m = /^\|\s*`([a-z][a-z0-9_]*)`\s*\|/.exec(line);
    if (m) out.set(m[1], { line: offset + i + 1, text: line });
  }
  return out;
}

/** docs/api/MCP.md tool reference: every tool table from Core Tools to Prompts. */
export function mcpInventory(text) {
  const lines = text.split(/\r?\n/);
  const { lines: section, offset } = mdSection(lines, /^## Core Tools/, /^## Prompts/);
  return tableFirstCellNames(section, offset);
}

/** docs/api/MCP.md §Legacy & absorbed names: the dispatch-only table. */
export function mcpLegacyInventory(text) {
  const lines = text.split(/\r?\n/);
  const { lines: section, offset } = mdSection(
    lines,
    /^## Legacy & absorbed names/,
    /^## Tool Surface Profiles/,
  );
  return tableFirstCellNames(section, offset);
}

/**
 * skills/vantadb-mcp/SKILL.md inventory: `**tool**` headings plus the
 * backticked names of the Tools column (3rd cell) of the group table.
 */
export function skillInventory(text) {
  const lines = text.split(/\r?\n/);
  const { lines: section, offset } = mdSection(
    lines,
    /^## Available MCP Tools/,
    /^## Response Envelope/,
  );
  const out = new Map();
  for (const [i, line] of section.entries()) {
    const bold = /^\*\*([a-z][a-z0-9_]*)\*\*/.exec(line);
    if (bold) out.set(bold[1], { line: offset + i + 1, text: line });
    if (!line.startsWith("|")) continue;
    const cells = line.split("|");
    if (cells.length < 5) continue; // header/separator or a 2-column table
    for (const q of cells[3].matchAll(/`([a-z][a-z0-9_]*)`/g)) {
      if (!out.has(q[1])) out.set(q[1], { line: offset + i + 1, text: line });
    }
  }
  return out;
}

/** A line that explicitly says a name is not part of the listed surface. */
export function markedUnlisted(text) {
  return /\(legacy alias|unlisted|dispatch-only/i.test(text);
}

/**
 * A SKILL.md name the code does not define is tolerated only when it is a
 * KNOWN absorbed dispatch-only name AND the line says so. The marker alone is
 * not enough: an invented `**fake_tool** (legacy alias)` must fail.
 */
export function skillExtraAllowed(name, entry, absorbed) {
  return absorbed.has(name) && markedUnlisted(entry.text);
}

// ── Checks ───────────────────────────────────────────────────────────────

/** Both directions of a set comparison, one error line per name. */
export function diffNames(label, expected, documented, { allowExtra = () => false } = {}) {
  const errors = [];
  for (const name of [...expected].sort()) {
    if (!documented.has(name))
      errors.push(`${label}: missing tool \`${name}\` (defined in source)`);
  }
  for (const [name, entry] of [...documented].sort(([a], [b]) => a.localeCompare(b))) {
    if (!expected.has(name) && !allowExtra(name, entry)) {
      errors.push(
        `${label}:${entry.line}: documents \`${name}\` but no tool definition produces it (remove it, or mark it unlisted/dispatch-only)`,
      );
    }
  }

  return errors;
}

/**
 * Every match of `re` must carry exactly `expected` as its numeric groups.
 * A pattern that no longer matches the document is an error too: a count the
 * gate cannot find is a count it cannot guard.
 */
export function claim(errors, label, text, re, expected) {
  let found = 0;
  const global = re.flags.includes("g") ? re : new RegExp(re.source, re.flags + "g");
  for (const m of text.matchAll(global)) {
    found++;
    const got = m.slice(1).map(Number);
    if (got.length !== expected.length || got.some((n, i) => n !== expected[i])) {
      errors.push(`${label}: doc says [${got.join(", ")}], code derives [${expected.join(", ")}]`);
    }
  }
  if (found === 0)
    errors.push(
      `${label}: claim pattern not found in the document (reworded? update the gate regex)`,
    );
  return found;
}

/** Non-tool table rows that live inside the MCP.md tool reference. */
const NON_TOOL_ROWS = new Set(["openai", "health", "unknown", "idle", "draining", "broken"]);

export function loadModel(read = defaultRead) {
  const toolsLines = read(TOOLS_RS).split(/\r?\n/);
  const base = toolNames(rustFnLines(toolsLines, "handle_tools_list"));
  const families = new Map(FAMILY_FILES.map((f) => [f, familyToolNames(read(f))]));
  const defined = union(base, ...families.values());
  const profiles = computeProfiles(profileArrays(toolsLines));
  const absorbed = absorbedNames(toolsLines);
  return { base, families, defined, profiles, absorbed };
}

/** Checks doc-comment profile and absorbed `code_*` counts in `config.rs`. */
export function checkConfigDocs(errors, configText, profiles, absorbed) {
  const absorbedCodeCount = [...absorbed].filter((n) => n.startsWith("code_")).length;
  const profileEntries = [
    ["brain", "Brain"],
    ["agent", "Agent"],
    ["full", "Full"],
    ["dev", "Developer"],
    ["memory", "Memory-only"],
  ];
  for (const [key, variantLabel] of profileEntries) {
    const want = profiles[key].size;
    claim(
      errors,
      `config.rs bullet \`${key}\``,
      configText,
      new RegExp(`^///\\s*-\\s*\`${key}\`\\s*\\((\\d+)\\s+(?:listed\\s+)?tools`, "m"),
      [want],
    );
    claim(
      errors,
      `config.rs ${variantLabel} variant doc`,
      configText,
      new RegExp(`^\\s*///\\s*${variantLabel} profile \\((\\d+)\\s+(?:listed\\s+)?tools\\)`, "m"),
      [want],
    );
  }
  claim(
    errors,
    "config.rs resolve_profile example",
    configText,
    /served (\d+) listed tools instead of (\d+)/m,
    [profiles.brain.size, profiles.full.size],
  );
  claim(
    errors,
    "config.rs absorbed code_* projections",
    configText,
    /(\d+)(?:\s+absorbed)?\s+`code_\*`\s*\r?\n?(?:\/\/\/\s*)?projections/g,
    [absorbedCodeCount],
  );
}

/** Checks docstring `TOOL PROFILES` counts and `EXPECTED_TOOLS` in `test-mcp.py`. */
export function checkTestMcpPy(errors, text, profiles) {
  const names = ["brain", "agent", "full", "dev", "memory"];
  for (const p of names) {
    const want = profiles[p].size;
    const re =
      p === "brain"
        ? /brain\s+\(default\):\s*(\d+) tools exact/m
        : new RegExp(`^\\s*${p}:\\s*(\\d+) tools exact`, "m");
    claim(errors, `test-mcp.py docstring \`${p}\``, text, re, [want]);
  }
  const blockMatch = /EXPECTED_TOOLS\s*=\s*\{([^}]*)\}/m.exec(text);
  if (!blockMatch) {
    errors.push("test-mcp.py: EXPECTED_TOOLS dict not found (reworded? update the gate regex)");
    return;
  }
  const block = blockMatch[1];
  for (const p of names) {
    const want = profiles[p].size;
    const entryMatch = new RegExp(`"${p}"\\s*:\\s*\\(\\s*(\\d+)\\s*,\\s*(\\d+)\\s*\\)`).exec(block);
    if (!entryMatch) {
      errors.push(`test-mcp.py EXPECTED_TOOLS: missing entry for \`${p}\``);
      continue;
    }
    const lo = Number(entryMatch[1]);
    const hi = Number(entryMatch[2]);
    if (lo !== want || hi !== want) {
      errors.push(
        `test-mcp.py EXPECTED_TOOLS[\`${p}\`]: doc says (${lo}, ${hi}), code derives (${want}, ${want})`,
      );
    }
  }
}

export function checkAll(model, docs) {
  const { base, families, defined, profiles, absorbed } = model;
  const errors = [];

  if (defined.size === 0)
    errors.push("source: parsed 0 tool definitions (the Rust shape changed?)");
  for (const name of [...profiles.full].sort()) {
    if (!defined.has(name))
      errors.push(`profile \`full\` lists \`${name}\` but no tool definition exists`);
  }
  for (const name of [...profiles.brain].sort()) {
    if (!defined.has(name))
      errors.push(`profile \`brain\` lists \`${name}\` but no tool definition exists`);
  }
  for (const name of [...absorbed].sort()) {
    if (profiles.full.has(name))
      errors.push(`\`${name}\` is absorbed (WIRE-02) but still listed in \`full\``);
  }
  for (const profile of ["agent", "dev", "memory"]) {
    for (const name of [...profiles[profile]].sort()) {
      if (!profiles.full.has(name))
        errors.push(
          `profile \`${profile}\` lists \`${name}\`, absent from \`full\` (every profile is a subset of full)`,
        );
    }
  }

  const extended = new Set([...defined].filter((n) => !base.has(n)));
  const listable = union(profiles.full, profiles.brain);
  const legacyOnly = [...absorbed].filter((n) => !listable.has(n));
  const known = new Set([...listable, ...legacyOnly]);
  const baseFull = [...base].filter((n) => profiles.full.has(n)).length;
  const listedIn = (familyFiles) =>
    [...union(...familyFiles.map((f) => families.get(f)))].filter((n) => profiles.full.has(n))
      .length;
  const extendedFull = [...extended].filter((n) => profiles.full.has(n)).length;
  const brainOnly =
    profiles.brain.size - [...profiles.brain].filter((n) => profiles.full.has(n)).length;
  const codeFamily = union(
    families.get("vantadb-mcp/src/code.rs"),
    families.get("vantadb-mcp/src/code_index.rs"),
    new Set([...families.get("vantadb-mcp/src/scenes.rs")].filter((n) => n.startsWith("code_"))),
  );

  // MCP.md: the tool reference documents every defined name; rows that are
  // table labels rather than tools are the explicit allowlist above.
  const mcp = docs.mcp;
  errors.push(
    ...diffNames("MCP.md", defined, mcpInventory(mcp), { allowExtra: (n) => NON_TOOL_ROWS.has(n) }),
  );

  // …and its legacy table must be exactly the absorbed names no profile lists:
  // a name there that absorbed_canonical() does not know is invented.
  errors.push(...diffNames("MCP.md legacy table", new Set(legacyOnly), mcpLegacyInventory(mcp)));

  const seenProfiles = new Set();
  for (const m of mcp.matchAll(/^\|\s*`(brain|agent|full|dev|memory)`[^|]*\|\s*(\d+)\s*\|/gm)) {
    seenProfiles.add(m[1]);
    const expected = profiles[m[1]].size;
    if (Number(m[2]) !== expected)
      errors.push(`MCP.md profile \`${m[1]}\`: doc says ${m[2]}, code derives ${expected}`);
  }
  for (const p of ["brain", "agent", "full", "dev", "memory"]) {
    if (!seenProfiles.has(p))
      errors.push(`MCP.md profile table: no row for \`${p}\` (every profile is documented)`);
  }

  // Family table (Count column): Core "58 defined (52 in `full` + 6
  // `brain`-exclusive)", code "4 listed (13 defined)", one number per family.
  const familyRows = new Map([
    ["Core", [base.size, baseFull, base.size - baseFull]],
    [
      "code_*",
      [listedIn(["vantadb-mcp/src/code.rs", "vantadb-mcp/src/code_index.rs"]), codeFamily.size],
    ],
    ["skill_*/bugfix_*", [listedIn(["vantadb-mcp/src/skills.rs"])]],
    ["wiki_*", [listedIn(["vantadb-mcp/src/wiki.rs"])]],
    ["context_assemble", [listedIn(["vantadb-mcp/src/context.rs"])]],
    ["scene_*", [listedIn(["vantadb-mcp/src/scenes.rs"])]],
    ["thread_*", [listedIn(["vantadb-mcp/src/threads.rs"])]],
    ["dream_*", [listedIn(["vantadb-mcp/src/dreams.rs"])]],
  ]);
  const familySeen = new Set();
  const familySection = mdSection(
    mcp.split(/\r?\n/),
    /^## Tool Families/,
    /^## Legacy & absorbed names/,
  ).lines;
  for (const line of familySection) {
    const cells = line.split("|").map((c) => c.trim());
    if (cells.length < 4) continue;
    const key = cells[1].replace(/[`\s]/g, "");
    const want = familyRows.get(key);
    if (!want) continue;
    familySeen.add(key);
    const got = [...cells[2].matchAll(/(\d+)/g)].map((m) => Number(m[1]));
    if (got.join(",") !== want.join(",")) {
      errors.push(
        `MCP.md family row ${key}: doc says [${got.join(", ")}], code derives [${want.join(", ")}]`,
      );
    }
  }
  for (const key of familyRows.keys())
    if (!familySeen.has(key)) errors.push(`MCP.md family table: no row \`${key}\``);

  claim(
    errors,
    "MCP.md Core Tools heading",
    mcp,
    /^## Core Tools \((\d+) defined: (\d+) in `full` \+ (\d+) `brain`-exclusive/m,
    [base.size, baseFull, base.size - baseFull],
  );
  claim(
    errors,
    "MCP.md Extended Tool Families heading",
    mcp,
    /^## Extended Tool Families \((\d+) defined; (\d+) listed\)/m,
    [extended.size, extendedFull],
  );
  claim(
    errors,
    "MCP.md Extended Tool Families arithmetic",
    mcp,
    /combined with the (\d+) Core tools in `handle_tools_list\(\)` =\s*\r?\n?(\d+) defined total/m,
    [base.size, defined.size],
  );
  claim(errors, "MCP.md migration full count", mcp, /pre-0\.8 default;\s*(\d+) tools\)/m, [
    profiles.full.size,
  ]);
  claim(
    errors,
    "MCP.md FIND-159 universe note",
    mcp,
    /\*\*(\d+) defined\*\* = `(\d+)` core[\s>]+.*?\+ `(\d+)` extended \(\*\*(\d+) listed\*\* \+ `(\d+)` `code_\*`[\s>]+absorbed[\s>]+.*?of which \*\*(\d+)\*\* are listable/s,
    [
      defined.size,
      base.size,
      extended.size,
      extendedFull,
      [...extended].filter((n) => absorbed.has(n) && !profiles.full.has(n)).length,
      listable.size,
    ],
  );
  claim(
    errors,
    "MCP.md FIND-908 profile measurement",
    mcp,
    /`(\d+)` in `full`, `(\d+)` in `brain`/m,
    [profiles.full.size, profiles.brain.size],
  );
  claim(
    errors,
    "MCP.md FIND-908 universe",
    mcp,
    /`(\d+)`[\s>]+listable across profiles \(`(\d+)` in `full` \+ `(\d+)` brain-exclusive\), `(\d+)` defined \(`(\d+)` \+ `(\d+)`[\s>]+absorbed `code_\*` projections\), `(\d+)` reachable/s,
    [
      listable.size,
      profiles.full.size,
      brainOnly,
      defined.size,
      listable.size,
      [...defined].filter((n) => absorbed.has(n) && !listable.has(n)).length,
      known.size,
    ],
  );
  claim(
    errors,
    "MCP.md Parity coverage line",
    mcp,
    /all \*\*(\d+)\*\*[\s>]+core tools: (\d+) in `full` \+ (\d+) `brain`-exclusive/m,
    [base.size, baseFull, base.size - baseFull],
  );
  claim(errors, "MCP.md full listed count", mcp, /(\d+) listed in `full`/g, [profiles.full.size]);
  claim(errors, "MCP.md full profile prose", mcp, /all (\d+) listed tools/g, [profiles.full.size]);
  claim(errors, "MCP.md dispatch universe", mcp, /(\d+) known in total/g, [known.size]);

  // SKILL.md: the inventory must cover every defined tool; a name it mentions
  // that the code does not define is allowed only when it is a KNOWN absorbed
  // name AND the line says so (legacy alias / unlisted / dispatch-only).
  const skill = docs.skill;
  errors.push(
    ...diffNames("SKILL.md", defined, skillInventory(skill), {
      allowExtra: (n, e) => skillExtraAllowed(n, e, absorbed),
    }),
  );
  const skillLines = skill.split(/\r?\n/);
  let listedClaims = 0;
  let definedClaims = 0;
  for (const [i, line] of skillLines.entries()) {
    if (line.startsWith("|")) continue; // the group table has its own per-family counts
    for (const m of line.matchAll(/(\d+) listed/g)) {
      listedClaims++;
      if (Number(m[1]) !== profiles.full.size)
        errors.push(
          `SKILL.md:${i + 1}: doc says ${m[1]} listed, code derives ${profiles.full.size}`,
        );
    }
    for (const m of line.matchAll(/(\d+) defined/g)) {
      definedClaims++;
      if (Number(m[1]) !== defined.size)
        errors.push(`SKILL.md:${i + 1}: doc says ${m[1]} defined, code derives ${defined.size}`);
    }
  }
  // A total claim that stopped matching is a check that stopped checking.
  if (listedClaims === 0)
    errors.push("SKILL.md: no 'N listed' total claim found (reworded? update the gate)");
  if (definedClaims === 0)
    errors.push("SKILL.md: no 'N defined' total claim found (reworded? update the gate)");

  // The group table's Count column: one row per family, each checked against
  // the code. A row the gate cannot map is an error (the table is the map).
  const groupExpected = [
    [/^Core/, baseFull],
    [/Skills & Bugfix/, listedIn(["vantadb-mcp/src/skills.rs"])],
    [/^Code Intelligence/, listedIn(["vantadb-mcp/src/code.rs", "vantadb-mcp/src/code_index.rs"])],
    [/^Wiki/, listedIn(["vantadb-mcp/src/wiki.rs"])],
    [/^Context Engine/, listedIn(["vantadb-mcp/src/context.rs"])],
    [/^Scenes/, listedIn(["vantadb-mcp/src/scenes.rs"])],
    [/^Threads/, listedIn(["vantadb-mcp/src/threads.rs"])],
    [/^Dreams/, listedIn(["vantadb-mcp/src/dreams.rs"])],
    [/^Brain surface/, brainOnly],
    [/^Dispatch-only/, legacyOnly.length],
  ];
  const groupRows = new Map(); // index in groupExpected → count parsed from the row
  for (const line of skillLines) {
    if (!line.startsWith("|")) continue;
    const cells = line.split("|").map((c) => c.trim());
    if (cells.length < 5) continue;
    const idx = groupExpected.findIndex(([re]) => re.test(cells[1]));
    if (idx === -1) continue;
    const m = /^(\d+)/.exec(cells[2]);
    if (m) groupRows.set(idx, m[1]);
  }
  groupExpected.forEach(([re, want], idx) => {
    if (!groupRows.has(idx))
      errors.push(`SKILL.md group table: no row matching ${re} (every group is mapped)`);
    else if (Number(groupRows.get(idx)) !== want) {
      errors.push(
        `SKILL.md group table ${re}: doc says ${groupRows.get(idx)}, code derives ${want}`,
      );
    }
  });
  const codeRow = skillLines.find((l) => /^\|\s*Code Intelligence/.test(l));
  const codeRowDefined = codeRow && /\((\d+) defined\)/.exec(codeRow);
  if (!codeRowDefined) errors.push("SKILL.md code row: no '(N defined)' count");
  else if (Number(codeRowDefined[1]) !== codeFamily.size) {
    errors.push(
      `SKILL.md code row: doc says ${codeRowDefined[1]} defined, code derives ${codeFamily.size}`,
    );
  }

  if (docs.config !== undefined) {
    checkConfigDocs(errors, docs.config, profiles, absorbed);
  }
  if (docs.testMcp !== undefined) {
    checkTestMcpPy(errors, docs.testMcp, profiles);
  }

  return errors;
}

// ── Entry points ─────────────────────────────────────────────────────────

function defaultRead(rel) {
  return fs.readFileSync(path.join(ROOT, rel), "utf8");
}

function runSelfTest() {
  let assertions = 0;
  const check = (cond, msg) => {
    assertions++;
    if (!cond) throw new Error(msg);
  };
  const eq = (name, got, want) => {
    const keys = (v) => (v instanceof Map ? [...v.keys()] : v instanceof Set ? [...v] : v).sort();
    const g = JSON.stringify(keys(got));
    const w = JSON.stringify(keys(want));
    check(g === w, `${name}: got ${g}, want ${w}`);
  };
  try {
    // A schema property called `name` is an object, not a tool.
    eq(
      "toolNames ignores schema properties",
      toolNames([
        "{",
        '  "name": "memory_put",',
        '  "properties": { "name": { "type": "string" } }',
        "}",
      ]),
      new Set(["memory_put"]),
    );
    // rustFnLines stops at the column-0 brace, so later test fixtures are out.
    const fnLines = [
      "pub fn handle_tools_list() {",
      '    "name": "a_tool",',
      "}",
      "fn test() {",
      '    "name": "fixture_tool",',
      "}",
    ];
    eq(
      "rustFnLines scopes to the fn",
      toolNames(rustFnLines(fnLines, "handle_tools_list")),
      new Set(["a_tool"]),
    );
    // Only `pub` definitions count: a test fn with an embedded fixture is not a family.
    eq(
      "familyToolNames ignores test fns",
      familyToolNames(
        [
          "pub(crate) fn code_tool_definitions() -> Vec<Value> {",
          "    vec![json!({",
          '        "name": "code_search",',
          "    })]",
          "}",
          "fn test_code_tool_definitions() {",
          "    vec![json!({",
          '        "name": "fixture_tool",',
          "    })]",
          "}",
        ].join("\n"),
      ),
      new Set(["code_search"]),
    );
    // Two dev_tools arrays stay distinct.
    const arrays = profileArrays([
      "fn profile_allowed_tools() {",
      "    let memory_tools = [",
      '        "memory_put",',
      "    ];",
      "    let dev_tools = [",
      '        "flush",',
      "    ];",
      "    Full => {",
      "        let dev_tools = [",
      '            "vacuum",',
      "        ];",
      "    }",
      "}",
    ]);
    eq("profileArrays keeps both dev arms", arrays.get("dev"), new Set(["flush"]));
    eq("profileArrays keys the second arm", arrays.get("dev#2"), new Set(["vacuum"]));
    // Markdown extraction: tool section only, Tools column only, bold headings.
    const md = [
      "## Available MCP Tools",
      "**memory_put** - x",
      "| Group | Count | Tools | Pre |",
      "| A | 2 | `a_one`, `a_two` | `not_a_tool` |",
      "## Response Envelope",
      "| `outside` | x |",
    ];
    eq(
      "skillInventory reads bold + Tools column",
      skillInventory(md.join("\n")),
      new Set(["memory_put", "a_one", "a_two"]),
    );
    // A stale count is REPORTED (the gate can fail).
    const errors = [];
    claim(errors, "fixture", "exposes 84 listed tools", /(\d+) listed/g, [88]);
    check(errors.length === 1, "claim did not report a stale count");
    // A missing pattern is reported too.
    const missing = [];
    claim(missing, "fixture", "nothing here", /(\d+) listed/g, [88]);
    check(missing.length === 1, "claim did not report a missing pattern");
    // Set diff in both directions.
    const diff = diffNames("fixture", new Set(["a"]), new Map([["b", { line: 1, text: "b" }]]));
    check(diff.length === 2, `diffNames: expected 2 errors, got ${diff.length}`);
    // An unlisted name is tolerated only when it is a KNOWN absorbed name AND
    // the line says so: the marker alone must not whitelist an invented tool.
    const absorbedFixture = new Set(["collection_list"]);
    check(
      skillExtraAllowed(
        "collection_list",
        { text: "**collection_list** (legacy alias, unlisted)" },
        absorbedFixture,
      ),
      "a marked, known legacy name should be allowed",
    );
    check(
      !skillExtraAllowed(
        "totally_fake_tool",
        { text: "**totally_fake_tool** (legacy alias)" },
        absorbedFixture,
      ),
      "the marker alone must not whitelist an invented name",
    );
    // config.rs doc counts and absorbed code_* projections are checked.
    const profileFixture = {
      brain: new Set(["a", "b"]),
      agent: new Set(["a", "b", "c"]),
      full: new Set(["a", "b", "c", "d", "e"]),
      dev: new Set(["a", "b", "c", "d"]),
      memory: new Set(["a"]),
    };
    const absorbedCodeFixture = new Set(["code_callers", "code_callees", "search_memory"]);
    const validConfig = [
      "/// - `brain` (2 tools, default): x",
      "/// - `agent` (3 tools): x",
      "/// - `full` (5 listed tools): x",
      "/// - `dev` (4 tools): x",
      "/// - `memory` (1 tools): x",
      "/// (2 API-04 aliases, 2 `code_*` projections)",
      "    /// Agent profile (3 tools)",
      "    /// Brain profile (2 listed tools)",
      "    /// Full profile (5 listed tools)",
      "    /// The 2 absorbed `code_*` projections stay dispatch-only",
      "    /// Developer profile (4 tools)",
      "    /// Memory-only profile (1 tools)",
      "/// served 2 listed tools instead of 5",
    ].join("\n");
    const cfgOk = [];
    checkConfigDocs(cfgOk, validConfig, profileFixture, absorbedCodeFixture);
    check(cfgOk.length === 0, `checkConfigDocs valid fixture failed: ${cfgOk.join("; ")}`);
    const cfgStale = [];
    checkConfigDocs(
      cfgStale,
      validConfig
        .replace("`full` (5 listed tools)", "`full` (4 listed tools)")
        .replace("The 2 absorbed", "The 1 absorbed"),
      profileFixture,
      absorbedCodeFixture,
    );
    check(
      cfgStale.length === 2,
      `checkConfigDocs stale fixture: expected 2 errors, got ${cfgStale.length}`,
    );
    // test-mcp.py docstring + EXPECTED_TOOLS dict are checked.
    const validTestMcp = [
      "TOOL PROFILES:",
      "  brain  (default): 2 tools exact",
      "  agent:            3 tools exact",
      "  full:             5 tools exact",
      "  dev:              4 tools exact",
      "  memory:           1 tools exact",
      "EXPECTED_TOOLS = {",
      '    "brain": (2, 2),',
      '    "agent": (3, 3),',
      '    "full": (5, 5),',
      '    "dev": (4, 4),',
      '    "memory": (1, 1),',
      "}",
    ].join("\n");
    const pyOk = [];
    checkTestMcpPy(pyOk, validTestMcp, profileFixture);
    check(pyOk.length === 0, `checkTestMcpPy valid fixture failed: ${pyOk.join("; ")}`);
    const pyStale = [];
    checkTestMcpPy(
      pyStale,
      validTestMcp
        .replace("full:             5 tools exact", "full:             4 tools exact")
        .replace('"dev": (4, 4),', '"dev": (3, 3),'),
      profileFixture,
    );
    check(
      pyStale.length === 2,
      `checkTestMcpPy stale fixture: expected 2 errors, got ${pyStale.length}`,
    );
    const pyMissing = [];
    checkTestMcpPy(pyMissing, validTestMcp.replace('"memory": (1, 1),\n', ""), profileFixture);
    check(
      pyMissing.length === 1,
      `checkTestMcpPy missing profile: expected 1 error, got ${pyMissing.length}`,
    );
  } catch (err) {
    console.error(`self-test FAILED: ${err.message}`);
    process.exitCode = 1;
    return;
  }
  console.log(`self-test: ${assertions} assertions OK`);
}

function main() {
  if (process.argv.includes("--self-test")) return runSelfTest();

  try {
    const model = loadModel();
    const short = (f) => path.basename(f, path.extname(f));
    const familyCounts = [...model.families].map(([f, s]) => `${short(f)}=${s.size}`).join(" ");
    const summary = `MCP tools: ${model.defined.size} defined (base=${
      model.base.size
    } ${familyCounts}); profiles: ${Object.entries(model.profiles)
      .map(([k, s]) => `${k}=${s.size}`)
      .join(" ")}; absorbed=${model.absorbed.size}`;
    console.log(summary);

    if (process.argv.includes("--counts")) return;

    const errors = checkAll(model, {
      mcp: defaultRead(MCP_MD),
      skill: defaultRead(SKILL_MD),
      config: defaultRead(CONFIG_RS),
      testMcp: defaultRead(TEST_MCP_PY),
    });
    if (errors.length > 0) {
      console.error(`\nFAIL: ${errors.length} MCP parity mismatch(es):`);
      for (const e of errors) console.error(`  - ${e}`);
      process.exitCode = 1;
      return;
    }
    console.log(
      `\nParity OK: ${MCP_MD}, ${SKILL_MD}, ${CONFIG_RS}, and ${TEST_MCP_PY} match the MCP tool surface.`,
    );
  } catch (err) {
    // A parser that cannot find its section fails closed with a message, not a
    // stack trace: the contract promises an actionable diff, not a crash.
    console.error(`FAIL: ${err.message}`);
    process.exitCode = 1;
  }
}

main();
