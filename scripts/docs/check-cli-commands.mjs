#!/usr/bin/env node
// scripts/docs/check-cli-commands.mjs
//
// PURPOSE
//   Every `vanta-cli …` command printed inside a fenced code block of the
//   user-facing docs must be a command `src/cli.rs` actually accepts: the
//   subcommand must be a variant of `enum Commands`, and every `--flag` must be
//   declared inside THAT variant's block (or be one of the `global = true` args
//   of `struct Cli`).
//
// WHY THIS EXISTS (onboarding review, 2026-12-02)
//   `README.md` told users to register the MCP server with
//   `vanta-cli mcp --profile brain`. There is no `--profile` on `mcp` — only on
//   `mcp init` — so the command exits 2 for every user who follows the README.
//   Nothing caught it: the docs never executed their own examples.
//
// WHY THE FLAG CHECK IS SCOPED PER VARIANT
//   A global `grep 'long = "'` would have PASSED that line, because `--profile`
//   does appear in cli.rs (under `init`). The scope is the whole point of this
//   gate; a per-file check is the bug it exists to catch.
//
// WHERE IT RUNS
//   Locally:  node scripts/docs/check-cli-commands.mjs
//             node scripts/docs/check-cli-commands.mjs path/to/draft.md
//             node scripts/docs/check-cli-commands.mjs --against-tag [vX.Y.Z]
//   CI:       .github/workflows/docs-gates.yml, job `packaging-and-cli-docs`
//
// FIND-946 (`--against-tag`): the gate above validates against the working
// tree's cli.rs, so it approves a documented command that only exists on
// `main` (e.g. `vanta-cli mcp init` before v0.9.0 shipped it). The optional
// `--against-tag [tag]` pass re-evaluates the same docs against the cli.rs
// AT that tag (default: latest `v*` tag) and WARNS — never fails — for every
// command that resolves today but not in the published release.
//
// USAGE / EXIT CODES
//   node scripts/docs/check-cli-commands.mjs [files…] [--self-test] [--against-tag [tag]]
//   0 = every command line resolves against src/cli.rs (--against-tag
//       warnings do not change the exit code)
//   1 = GATE FAILED — an unknown subcommand or a flag outside its variant's scope
//   2 = cannot evaluate (cli.rs unreadable, `enum Commands` not found) — NOT a pass

import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { abs, ROOT } from "./lib.mjs";
import { isAbsolute, relative } from "node:path";

// --------------------------------------------------------------------- policy

export const CLI_SOURCE = "src/cli.rs";

/** The docs this gate owns. Adding a file here is the only way to widen it. */
export const DOC_TARGETS = [
  "README.md",
  "README_ES.md",
  "docs/user/QUICKSTART.md",
  "docs/api/MCP.md",
];

/** clap generates these for every command; they are never declared in cli.rs. */
const BUILTIN_FLAGS = new Set(["help", "version"]);

// ------------------------------------------------------------- rust scanning
//
// `cli.rs` is parsed, not grepped. A tiny lexer blanks line/block comments and
// string contents so brace counting cannot be fooled by the `{` inside
// `'{"status": {"$eq": "inactive"}}'` (a real doc comment in the file) or by the
// `#[command(after_help = "…")]` multi-line string above `enum MigrateCommand`.
// Blanking preserves indices, so `raw` and `clean` slices address the same text.

export function stripRustSource(src) {
  const out = src.split("");
  const n = src.length;
  let i = 0;
  let state = "code";
  const blank = (k) => {
    if (out[k] !== "\n") out[k] = " ";
  };
  while (i < n) {
    const c = src[i];
    const d = src[i + 1];
    if (state === "code") {
      if (c === "/" && d === "/") {
        state = "line";
        blank(i);
        blank(i + 1);
        i += 2;
        continue;
      }
      if (c === "/" && d === "*") {
        state = "block";
        blank(i);
        blank(i + 1);
        i += 2;
        continue;
      }
      if (c === '"') {
        state = "string";
        blank(i);
        i++;
        continue;
      }
      // char literal `'x'` / `'\n'`: only the quoted form, never a lifetime.
      if (c === "'" && (src[i + 2] === "'" || d === "\\")) {
        state = "char";
        blank(i);
        i++;
        continue;
      }
      i++;
      continue;
    }
    if (state === "line") {
      if (c === "\n") {
        state = "code";
        i++;
        continue;
      }
      blank(i);
      i++;
      continue;
    }
    if (state === "block") {
      if (c === "*" && d === "/") {
        blank(i);
        blank(i + 1);
        state = "code";
        i += 2;
        continue;
      }
      blank(i);
      i++;
      continue;
    }
    // string / char
    if (c === "\\") {
      blank(i);
      blank(i + 1);
      i += 2;
      continue;
    }
    if (c === '"' && state === "string") {
      blank(i);
      state = "code";
      i++;
      continue;
    }
    if (c === "'" && state === "char") {
      blank(i);
      state = "code";
      i++;
      continue;
    }
    blank(i);
    i++;
  }
  return out.join("");
}

const OPEN = { "{": "}", "(": ")", "[": "]" };
const CLOSE = new Set(Object.values(OPEN));
const isOpener = (c) => c === "{" || c === "(" || c === "[";
const isCloser = (c) => c === "}" || c === ")" || c === "]";

/** Index of the bracket that closes the one at `open`, or -1. */
function matchBracket(clean, open) {
  let depth = 0;
  for (let i = open; i < clean.length; i++) {
    if (isOpener(clean[i])) depth++;
    else if (isCloser(clean[i])) {
      depth--;
      if (depth === 0) return i;
    }
  }
  return -1;
}

/** Ranges between top-level commas (commas inside `[…](){}` do not split). */
function splitTopLevel(clean, start, end) {
  const parts = [];
  let depth = 0;
  let from = start;
  for (let i = start; i < end; i++) {
    const c = clean[i];
    if (isOpener(c)) depth++;
    else if (isCloser(c)) depth--;
    else if (c === "," && depth === 0) {
      parts.push([from, i]);
      from = i + 1;
    }
  }
  if (from < end) parts.push([from, end]);
  return parts;
}

const KEYWORDS = new Set(["pub", "mut", "const", "unsafe", "ref"]);

/** First identifier outside `[…]` attributes, skipping field keywords. */
function firstIdent(clean, start, end) {
  let depth = 0;
  for (let i = start; i < end; i++) {
    const c = clean[i];
    if (isOpener(c)) {
      depth++;
      continue;
    }
    if (isCloser(c)) {
      depth--;
      continue;
    }
    if (depth !== 0 || !/[A-Za-z_]/.test(c)) continue;
    let j = i;
    while (j < end && /[A-Za-z0-9_]/.test(clean[j])) j++;
    const name = clean.slice(i, j);
    if (KEYWORDS.has(name)) {
      i = j - 1;
      continue;
    }
    return { name, start: i, end: j };
  }
  return null;
}

/** `RebuildIndex` -> `rebuild-index`, `require_auth` -> `require-auth`. */
export function kebab(name) {
  return name
    .replace(/_/g, "-")
    .replace(/([a-z0-9])([A-Z])/g, "$1-$2")
    .toLowerCase();
}

function aliasesOf(rawAttr) {
  const out = [];
  const re = /(?:visible_)?alias(?:es)?\s*=\s*(\[[^\]]*\]|"[^"]*")/g;
  let m;
  while ((m = re.exec(rawAttr))) {
    for (const q of m[1].match(/"([^"]*)"/g) || []) out.push(q.slice(1, -1));
  }
  return out;
}

function attributesIn(raw, clean, start, end) {
  const attrs = [];
  for (let i = start; i < end; i++) {
    if (clean[i] !== "#") continue;
    const open = clean[i + 1] === "[" ? i + 1 : -1;
    if (open < 0) continue;
    const close = matchBracket(clean, open);
    if (close < 0 || close >= end) continue;
    attrs.push({ raw: raw.slice(i, close + 1), clean: clean.slice(i, close + 1) });
    i = close;
  }
  return attrs;
}

/** Fields of a struct body: `#[arg(…)] name: Type`. */
function parseFields(raw, clean, start, end) {
  const fields = [];
  for (const [s, e] of splitTopLevel(clean, start, end)) {
    const attrs = attributesIn(raw, clean, s, e);
    const ident = firstIdent(clean, s, e);
    if (!ident) continue;
    const rest = clean.slice(ident.end, e);
    const colon = rest.indexOf(":");
    const typeIdent = colon >= 0 ? firstIdent(clean, ident.end + colon + 1, e) : null;
    fields.push({
      name: ident.name,
      attrs,
      type: typeIdent ? typeIdent.name : null,
      isSubcommandField: attrs.some((a) => /\bsubcommand\b/.test(a.clean)),
    });
  }
  return fields;
}

function flagsOfField(field) {
  const flags = [];
  let explicit = null;
  for (const a of field.attrs) {
    const m = /long\s*=\s*"([^"]+)"/.exec(a.raw);
    if (m) explicit = m[1];
  }
  if (explicit) flags.push(explicit);
  else if (field.attrs.some((a) => /(^|[^A-Za-z0-9_])long([^A-Za-z0-9_]|$)/.test(a.clean))) {
    flags.push(kebab(field.name));
  }
  for (const a of field.attrs) for (const al of aliasesOf(a.raw)) flags.push(al);
  return flags;
}

/**
 * cli.rs -> { globals:Set, enums:Map<name, Map<kebabVariant, {flags,subEnum}>>,
 *             root }
 */
export function buildModel(src) {
  const raw = src;
  const clean = stripRustSource(src);
  const globals = new Set();

  const structOpen = (() => {
    const m = /\bpub\s+struct\s+Cli\s*\{/.exec(clean);
    return m ? clean.indexOf("{", m.index) : -1;
  })();
  if (structOpen >= 0) {
    const close = matchBracket(clean, structOpen);
    for (const f of parseFields(raw, clean, structOpen + 1, close)) {
      const isGlobal = f.attrs.some((a) =>
        /(^|[^A-Za-z0-9_])global([^A-Za-z0-9_]|$)/.test(a.clean),
      );
      if (!isGlobal) continue;
      for (const flag of flagsOfField(f)) globals.add(flag);
    }
  }

  const enums = new Map();
  const re = /\bpub\s+enum\s+([A-Za-z_][A-Za-z0-9_]*)\s*\{/g;
  let m;
  while ((m = re.exec(clean))) {
    const open = clean.indexOf("{", m.index + m[0].length - 1);
    const close = matchBracket(clean, open);
    if (open < 0 || close < 0) continue;
    enums.set(m[1], parseVariants(raw, clean, open + 1, close));
  }

  return { globals, enums, root: enums.get("Commands") ?? null };
}

function parseVariants(raw, clean, start, end) {
  const variants = new Map();
  for (const [s, e] of splitTopLevel(clean, start, end)) {
    const ident = firstIdent(clean, s, e);
    if (!ident) continue;
    const flags = new Set();
    let subEnum = null;

    // What follows the name: `{ … }` (named fields) or `(Type)` (tuple variant).
    let i = ident.end;
    while (i < e && /\s/.test(clean[i])) i++;
    if (clean[i] === "(") {
      const close = matchBracket(clean, i);
      const inner = firstIdent(clean, i + 1, close);
      if (inner) subEnum = inner.name;
    } else if (clean[i] === "{") {
      const close = matchBracket(clean, i);
      for (const f of parseFields(raw, clean, i + 1, close)) {
        for (const flag of flagsOfField(f)) flags.add(flag);
        if (f.isSubcommandField && f.type) subEnum = f.type;
      }
    }
    variants.set(kebab(ident.name), { name: ident.name, flags, subEnum });
  }
  return variants;
}

// --------------------------------------------------------------- doc parsing

const FENCE = /^\s*(```|~~~)/;

/**
 * Logical command lines of the fenced blocks in one document.
 * Backslash continuations are joined so a `put \` + its `--flags` lines are
 * judged as the one command a shell would run.
 */
export function commandLines(text) {
  const lines = String(text).split(/\r?\n/);
  const out = [];
  let inFence = false;
  let pending = null;

  const flush = () => {
    if (pending) out.push(pending);
    pending = null;
  };

  lines.forEach((line, idx) => {
    if (FENCE.test(line)) {
      flush();
      inFence = !inFence;
      return;
    }
    if (!inFence) return;

    const text0 = pending ? `${pending.text} ${line.trim()}` : line;
    const continues = /\\\s*$/.test(text0);
    pending = { text: text0.replace(/\\\s*$/, ""), line: pending ? pending.line : idx + 1 };
    if (!continues) flush();
  });
  flush();
  return out;
}

/** Strip a trailing `# comment`, ignoring `#` inside quotes. */
function stripTrailingComment(s) {
  let q = null;
  for (let i = 0; i < s.length; i++) {
    const c = s[i];
    if (q) {
      if (c === q) q = null;
    } else if (c === '"' || c === "'") q = c;
    else if (c === "#") return s.slice(0, i);
  }
  return s;
}

function tokenize(s) {
  return s.match(/"[^"]*"|'[^']*'|\S+/g) || [];
}

/**
 * Resolve one command tail (everything after `vanta-cli`) against the model.
 *
 * @returns {{ kind: "ok" } | { kind: "skip", why: string } | { kind: "fail", message: string }}
 */
export function resolveCommand(tail, model) {
  const tokens = tokenize(stripTrailingComment(tail));
  if (!tokens.length)
    return { kind: "skip", why: "no command shown (JSON fragment, path or env var)" };

  let idx = 0;
  // `cargo run --bin vanta-cli -- <cmd>`: cargo's own `--` separator.
  while (tokens[idx] === "--") idx++;
  if (idx >= tokens.length) return { kind: "skip", why: "no subcommand (bare binary name)" };

  const first = tokens[idx];
  if (!/^[A-Za-z_-]/.test(first)) {
    // `echo 'source <(COMPLETE=bash vanta-cli)'` and similar shell fragments.
    return { kind: "skip", why: "not a command invocation (shell fragment)" };
  }

  const scope = new Set(model.globals);
  const allowed = (flag) => scope.has(flag) || BUILTIN_FLAGS.has(flag);
  const normalize = (t) => t.replace(/^--/, "").replace(/=.*$/, "");

  let variant = null;
  if (first.startsWith("-")) {
    if (!allowed(normalize(first))) {
      return { kind: "fail", message: `unknown global flag '${first}' (before any subcommand)` };
    }
    idx++;
  } else if (model.root && model.root.has(first)) {
    variant = model.root.get(first);
    for (const f of variant.flags) scope.add(f);
    idx++;
  } else {
    const known = model.root ? [...model.root.keys()].slice(0, 6).join(", ") : "";
    return {
      kind: "fail",
      message: `unknown subcommand '${first}' — not a variant of enum Commands${
        known ? ` (e.g. ${known}, …)` : ""
      }`,
    };
  }

  let entered = false;

  for (; idx < tokens.length; idx++) {
    const t = tokens[idx];
    if (t.startsWith("--") && t.length > 2) {
      const flag = normalize(t);
      if (!allowed(flag)) {
        const ctx = variant ? `'vanta-cli ${variantNameOf(model, variant)}'` : "this command";
        return {
          kind: "fail",
          message: `flag '--${flag}' is not declared for ${ctx} (nor as a global arg)`,
        };
      }
      continue;
    }
    if (t.startsWith("-") && t.length > 1) continue; // short flags: not validated here
    // Positional, unless it is the nested subcommand of the variant we are in.
    if (!entered && variant?.subEnum) {
      const sub = model.enums.get(variant.subEnum);
      if (sub && sub.has(t)) {
        variant = sub.get(t);
        for (const f of variant.flags) scope.add(f);
        entered = true;
        continue;
      }
    }
    // Plain positional argument (query, path, value) — clap accepts these.
  }
  return { kind: "ok" };
}

function variantNameOf(model, variant) {
  if (!model.root) return "";
  for (const [k] of model.root) if (model.root.get(k) === variant) return k;
  for (const [, variants] of model.enums)
    for (const [k, v] of variants) if (v === variant) return k;
  return "";
}

/** The first `vanta-cli` on the line is the command; later ones are paths. */
function tailOf(line) {
  const m = /\bvanta-cli\b/.exec(line);
  if (!m) return null;
  const rest = line.slice(m.index + m[0].length);
  const second = /\bvanta-cli\b/.exec(rest);
  return second ? rest.slice(0, second.index) : rest;
}

/** Runs the whole rule over a set of {path, text} documents. */
export function evaluate({ docs, model }) {
  const rows = [];
  const failures = [];
  const skips = [];
  let checked = 0;

  for (const doc of docs) {
    for (const cmd of commandLines(doc.text)) {
      const tail = tailOf(cmd.text);
      if (tail == null) continue;
      const r = resolveCommand(tail, model);
      if (r.kind === "skip") {
        skips.push({ path: doc.path, line: cmd.line, why: r.why, text: cmd.text.trim() });
        continue;
      }
      checked++;
      const row = { path: doc.path, line: cmd.line, text: cmd.text.trim(), ok: r.kind === "ok" };
      rows.push(row);
      if (!row.ok) failures.push({ ...row, message: r.message });
    }
  }
  return { checked, rows, failures, skips, pass: failures.length === 0 };
}

// ---------------------------------------------------------- --against-tag pass

/**
 * Commands that resolve against HEAD but not against the tag model: the
 * documented command exists today but not in the published release.
 * Matched by (path, line, text) so the two evaluations stay comparable.
 */
export function tagWarnings(headResult, tagResult) {
  const failedAtTag = new Set(tagResult.failures.map((f) => `${f.path}:${f.line}:${f.text}`));
  return headResult.rows
    .filter((r) => r.ok && failedAtTag.has(`${r.path}:${r.line}:${r.text}`))
    .map((r) => {
      const f = tagResult.failures.find(
        (x) => x.path === r.path && x.line === r.line && x.text === r.text,
      );
      return { ...r, message: f ? f.message : "does not resolve at the tag" };
    });
}

/** `src/cli.rs` as of `tag`, via `git show`. Throws when the tag/path is absent. */
export function cliSourceAtTag(tag) {
  return execFileSync("git", ["show", `${tag}:${CLI_SOURCE}`], {
    cwd: ROOT,
    encoding: "utf8",
    stdio: ["ignore", "pipe", "pipe"],
  });
}

/** The requested tag, or the latest `v*` release tag when none was given. */
export function resolveTag(explicit) {
  if (explicit) return explicit;
  return execFileSync("git", ["describe", "--tags", "--abbrev=0"], {
    cwd: ROOT,
    encoding: "utf8",
  }).trim();
}

// ---------------------------------------------------------------- self-test

const FIXTURE_CLI = `
pub struct Cli {
    /// Path to the database directory.
    #[arg(short, long, env = "VANTADB_STORAGE_PATH", default_value = "./db", global = true)]
    pub db: String,

    /// Enable verbose output
    #[arg(short, long, global = true)]
    pub verbose: bool,

    /// Optional memory limit
    #[arg(long, env = "VANTADB_MEMORY_LIMIT", global = true)]
    pub memory_limit: Option<String>,

    /// Machine-readable JSON on stdout
    #[arg(long, global = true)]
    pub json: bool,

    #[command(subcommand)]
    pub command: Commands,
}

pub enum Commands {
    /// Save a key-value pair
    Put {
        /// Namespace for the key
        #[arg(long, add = clap_complete::ArgValueCompleter::new(foo::bar))]
        namespace: String,
        /// Metadata as JSON, e.g. '{"k":"v"}'
        #[arg(long)]
        metadata: Option<String>,
    },

    /// Import records (--in, alias --input)
    Import {
        #[arg(long = "in", alias = "input")]
        input: Option<PathBuf>,
        /// Keep the hidden alias documented
        #[arg(long = "query", hide = true)]
        query_flag: Option<String>,
    },

    /// Rebuild all indexes
    RebuildIndex,

    /// Generate shell completion scripts
    Completions {
        #[arg(long, value_enum)]
        shell: Shell,
    },

    /// Start the HTTP or MCP server wrapper
    Server {
        #[arg(long)]
        http: bool,
        #[arg(long)]
        mcp: bool,
        #[arg(long, short, env = "VANTADB_PORT")]
        port: Option<u16>,
    },

    /// Configure VantaDB for an IDE client
    #[command(subcommand)]
    Mcp(McpCommand),
}

pub enum McpCommand {
    /// Inject the configuration
    Init {
        /// MCP profile
        #[arg(long, default_value = "brain")]
        profile: String,
    },
}
`;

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

  const model = buildModel(FIXTURE_CLI);
  const run = (line) => resolveCommand(tailOf(line) ?? "", model);

  check("parse: bare `long` on a snake_case field becomes a kebab flag", () => {
    const server = model.root.get("server");
    assert(server.flags.has("port"), `flags: ${[...server.flags].join(",")}`);
    assert(server.flags.has("http") && server.flags.has("mcp"), "http/mcp missing");
  });
  check('parse: explicit `long = "in"` and its alias are both accepted', () => {
    const imp = model.root.get("import");
    assert(imp.flags.has("in"), "in missing");
    assert(imp.flags.has("input"), "alias input missing");
  });
  check("parse: a hidden alias declared as its own long is a flag", () => {
    assert(model.root.get("import").flags.has("query"), "query missing");
  });
  check("parse: globals come from struct Cli, kebab-cased", () => {
    for (const g of ["db", "verbose", "memory-limit", "json"]) {
      assert(model.globals.has(g), `missing global ${g}`);
    }
  });
  check("parse: enum Commands and its nested McpCommand are separate scopes", () => {
    assert(model.root.has("mcp"), "mcp variant missing");
    assert(model.enums.get("McpCommand").has("init"), "nested init missing");
    assert(!model.root.get("mcp").flags.has("profile"), "--profile must NOT leak into mcp");
  });

  // The two assertions the whole gate exists for.
  check("gate: `vanta-cli mcp --profile brain` FAILS (the line that shipped)", () => {
    const r = run("vanta-cli mcp --profile brain");
    assert(r.kind === "fail", `expected fail, got ${r.kind}`);
    assert(/--profile/.test(r.message), `message must name the flag: ${r.message}`);
  });
  check("gate: `vanta-cli mcp init --profile brain` PASSES (nested subcommand)", () => {
    const r = run("vanta-cli mcp init --profile brain");
    assert(r.kind === "ok", `expected ok, got ${r.kind}: ${r.message ?? ""}`);
  });
  check("gate: `vanta-cli server --mcp --db X` PASSES", () => {
    const r = run("vanta-cli server --mcp --db X");
    assert(r.kind === "ok", `expected ok, got ${r.kind}: ${r.message ?? ""}`);
  });

  check("gate: a flag of a SIBLING variant fails (scope is per variant)", () => {
    const r = run("vanta-cli rebuild-index --http");
    assert(r.kind === "fail", "expected fail");
    assert(/--http/.test(r.message), "must name the flag");
  });
  check("gate: a global flag is accepted on any variant", () => {
    assert(run("vanta-cli rebuild-index --db ./x --json").kind === "ok", "globals must pass");
  });
  check("gate: unknown subcommand fails and names it", () => {
    const r = run("vanta-cli frobnicate --db x");
    assert(r.kind === "fail" && /frobnicate/.test(r.message), "must fail naming frobnicate");
  });
  check("gate: `--flag=value` form is validated on the flag name", () => {
    assert(run("vanta-cli server --mcp=true --db=x").kind === "ok", "=value form must pass");
    assert(run("vanta-cli server --nope=1").kind === "fail", "=value form must still validate");
  });
  check("gate: trailing shell comment is not parsed as arguments", () => {
    assert(
      run("vanta-cli server --mcp --db x  # launch the daemon").kind === "ok",
      "comment must be dropped",
    );
  });
  check("gate: `cargo run --bin vanta-cli -- …` is a real invocation", () => {
    assert(run("cargo run --bin vanta-cli -- put --db ./x").kind === "ok", "cargo separator");
  });
  check("gate: a shell fragment is skipped, not failed", () => {
    const r = run("echo 'source <(COMPLETE=bash vanta-cli)' >> ~/.bashrc");
    assert(r.kind === "skip", `expected skip, got ${r.kind}`);
  });
  check('gate: a bare binary mention (JSON `"command": "vanta-cli",`) is skipped', () => {
    assert(run('"command": "vanta-cli",').kind === "skip", "expected skip");
  });
  check("gate: the second vanta-cli on a line (redirect target) is ignored", () => {
    const r = run("vanta-cli completions --shell bash > ~/.cache/completions/vanta-cli");
    assert(r.kind === "ok", `expected ok, got ${r.kind}: ${r.message ?? ""}`);
  });

  check("fences: only fenced blocks are read, and \\ continuations are joined", () => {
    const md = [
      "Prose with `vanta-cli mcp --bogus` inline is out of scope.",
      "```bash",
      "vanta-cli put \\",
      "  --db ./x \\",
      "  --namespace n",
      "```",
      "vanta-cli frobnicate",
    ].join("\n");
    const cmds = commandLines(md);
    assert(cmds.length === 1, `expected 1 logical command, got ${cmds.length}`);
    assert(cmds[0].text.includes("--namespace n"), `continuation not joined: ${cmds[0].text}`);
    const r = evaluate({ docs: [{ path: "fixture.md", text: md }], model });
    assert(r.pass, "the fenced command is valid");
    assert(r.checked === 1, `expected 1 checked, got ${r.checked}`);
  });
  check(
    "tag: a command that resolves today but not at the tag is a warning, not the gate's verdict",
    () => {
      // A fixture "release" whose McpCommand has no `init` (the v0.9.0 shape).
      const oldSrc = FIXTURE_CLI.replace(
        /pub enum McpCommand \{[\s\S]*?\n\}/,
        "pub enum McpCommand {\n    /// Old release: call only\n    Call,\n}",
      );
      const oldModel = buildModel(oldSrc);
      const docs = [{ path: "fixture.md", text: "```sh\nvanta-cli mcp init --profile brain\n```" }];
      const head = evaluate({ docs, model });
      const atTag = evaluate({ docs, model: oldModel });
      assert(head.pass, "the command resolves against HEAD");
      assert(!atTag.pass, "the same command must NOT resolve against the old release");
      const warns = tagWarnings(head, atTag);
      assert(warns.length === 1, `expected 1 tag warning, got ${warns.length}`);
      assert(warns[0].line === 2, `warning must carry the doc line, got ${warns[0].line}`);
    },
  );

  check("fences: a bad command inside a fence is reported with its line number", () => {
    const md = ["# t", "", "```sh", "vanta-cli mcp --profile brain", "```"].join("\n");
    const r = evaluate({ docs: [{ path: "fixture.md", text: md }], model });
    assert(!r.pass, "must fail");
    assert(r.failures[0].line === 4, `line ${r.failures[0].line} != 4`);
    assert(r.failures[0].path === "fixture.md", "must name the file");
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

// ---------------------------------------------------------------------- main

const USAGE = [
  "check-cli-commands.mjs — `vanta-cli …` lines in the docs vs src/cli.rs",
  "",
  "  (no args)            gate: the 4 user docs",
  "  <file>…              gate: those files instead (drafts, new docs)",
  "  --self-test          built-in assertions, synthetic cli.rs, no repo files",
  "  --against-tag [tag]  also warn (never fail) when a documented command does",
  "                       not exist at <tag> (default: latest v* tag)",
  "",
  "exit: 0 ok · 1 gate failed · 2 cannot evaluate (not a pass)",
].join("\n");

function main() {
  const args = process.argv.slice(2);
  if (args.includes("--help")) {
    console.log(USAGE);
    return 0;
  }
  if (args.includes("--self-test")) return selfTest() ? 0 : 1;

  // --against-tag [tag]: optional pass that WARNS (never fails) for commands
  // absent from the published release. A following non-flag, non-.md token is
  // the tag; anything else means "latest v* tag".
  let againstTag = null;
  const rest = [];
  for (let i = 0; i < args.length; i++) {
    const a = args[i];
    if (a === "--against-tag") {
      const next = args[i + 1];
      if (next && !next.startsWith("-") && !existsSync(abs(next))) {
        againstTag = next;
        i++;
      } else {
        againstTag = "";
      }
    } else if (a.startsWith("--against-tag=")) {
      againstTag = a.slice("--against-tag=".length);
    } else {
      rest.push(a);
    }
  }

  const unknown = rest.filter((a) => a.startsWith("--"));
  if (unknown.length) {
    console.error(`unknown argument(s): ${unknown.join(", ")}\n`);
    console.error(USAGE);
    return 2;
  }

  let src;
  try {
    src = readFileSync(abs(CLI_SOURCE), "utf8");
  } catch {
    console.error(`DEGRADED (exit 2): ${CLI_SOURCE} is not readable from ${ROOT}`);
    return 2;
  }
  const model = buildModel(src);
  if (!model.root) {
    console.error(`DEGRADED (exit 2): no \`pub enum Commands\` found in ${CLI_SOURCE}`);
    return 2;
  }

  const paths = rest.length ? rest : DOC_TARGETS;
  const docs = [];
  for (const p of paths) {
    const full = isAbsolute(p) ? p : abs(p);
    try {
      docs.push({
        path: isAbsolute(p) ? p.split("\\").join("/") : p,
        full,
        text: readFileSync(full, "utf8"),
      });
    } catch {
      console.error(`DEGRADED (exit 2): ${p} is not readable`);
      return 2;
    }
  }

  const result = evaluate({ docs, model });
  const inCi = process.env.GITHUB_ACTIONS === "true";

  for (const f of result.failures) {
    if (inCi) console.log(`::error file=${f.path},line=${f.line}::${f.message}`);
    else {
      console.error(`${f.path}:${f.line}: ${f.message}`);
      console.error(`  $ ${f.text}`);
    }
  }

  console.log(
    `\nvanta-cli: ${result.checked} command line(s) checked in ${docs.length} file(s), ` +
      `${result.failures.length} failure(s); ${result.skips.length} line(s) mentioned the binary ` +
      `but showed no command (JSON fragments, paths, shell fragments).`,
  );

  // FIND-946: --against-tag warnings never change the exit code.
  if (againstTag !== null) {
    let tag;
    let tagModel;
    try {
      tag = resolveTag(againstTag || undefined);
      tagModel = buildModel(cliSourceAtTag(tag));
      if (!tagModel.root) throw new Error(`no \`pub enum Commands\` in ${CLI_SOURCE} at ${tag}`);
    } catch (e) {
      console.error(
        `DEGRADED (exit 2): cannot read ${CLI_SOURCE} at tag '${againstTag || "(latest)"}': ${
          e.message
        }`,
      );
      return 2;
    }
    const warns = tagWarnings(result, evaluate({ docs, model: tagModel }));
    if (warns.length) {
      console.log(
        `\nWARN (--against-tag ${tag}): ${warns.length} documented command(s) do not exist in the published release:`,
      );
      for (const w of warns) console.log(`  ${w.path}:${w.line}: ${w.message}  $ ${w.text}`);
    } else {
      console.log(
        `\nOK (--against-tag ${tag}): every checked command also resolves in the published release.`,
      );
    }
  }

  if (!result.pass) {
    console.log(
      "\nHow to fix: either correct the documented command, or declare the flag in that\n" +
        "variant's block in src/cli.rs. A flag that lives under another variant is the bug.",
    );
    return 1;
  }
  console.log(
    `OK: every documented command resolves against ${CLI_SOURCE} ` +
      `(globals: ${[...model.globals].map((g) => `--${g}`).join(" ")}).`,
  );
  return 0;
}

const isDirectRun =
  process.argv[1] && process.argv[1].replace(/\\/g, "/").endsWith("check-cli-commands.mjs");
if (isDirectRun) process.exit(main());
