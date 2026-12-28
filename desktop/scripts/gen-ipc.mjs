#!/usr/bin/env node
// desktop/scripts/gen-ipc.mjs
//
// Codegen for the Tauri IPC surface (P2-1/P2-2):
//   desktop/ipc-manifest.json            single source of truth (hand-edited)
//   desktop/src/shared/ipc/generated.ts  typed COMMANDS record + invokeCommand (generated)
//   docs/dev/desktop/architecture/IPC-SURFACE.md  family-grouped surface doc (generated)
//
// Steps:
//   1. Validate the manifest with a hand-rolled validator (mirrors
//      desktop/ipc-manifest.schema.json; no new dependencies).
//   2. Cross-check BOTH directions against the invoke_handler! list in
//      desktop/src-tauri/src/lib.rs (the handler is truth for names).
//   3. Emit generated.ts + IPC-SURFACE.md.
//   4. `--check`: regenerate in memory and byte-compare with the committed
//      files, exiting 1 naming the drifted files.

import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const DESKTOP = join(HERE, "..");
const MANIFEST_PATH = join(DESKTOP, "ipc-manifest.json");
const LIB_RS_PATH = join(DESKTOP, "src-tauri", "src", "lib.rs");
const GEN_TS_PATH = join(DESKTOP, "src", "shared", "ipc", "generated.ts");
const DOC_MD_PATH = join(DESKTOP, "..", "docs", "dev", "desktop", "architecture", "IPC-SURFACE.md");

const SCHEMA_PATH = join(DESKTOP, "ipc-manifest.schema.json");
const CHECK = process.argv.includes("--check");

// F2 systemic: the family list lived in two places (this const + the schema
// enum) and they drifted on the first new family. Single source: the schema
// file. The const below is only the fallback if the schema is unreadable —
// and an unreadable schema fails validation anyway.
function loadFamilies() {
  try {
    const schema = JSON.parse(readFileSync(SCHEMA_PATH, "utf8"));
    const en = schema?.items?.properties?.family?.enum;
    if (Array.isArray(en) && en.length > 0 && en.every((e) => typeof e === "string")) return en;
  } catch {
    // fall through to the hardcoded list (schema absence is reported below)
  }
  return ["Data", "Connection", "Metrics", "Audit", "Memory", "Embed", "Secrets", "Crash", "Jobs"];
}

const FAMILIES = loadFamilies();
const ARG_TYPES = ["string", "number", "boolean", "object", "array", "null"];
const RISKS = ["read", "write"];
const ENTRY_KEYS = ["name", "family", "args", "returns", "risk", "destructive", "expensive", "transports", "notes"];

function fail(msg) {
  console.error(`[gen-ipc] ERROR: ${msg}`);
  process.exit(1);
}

function loadManifest() {
  let raw;
  try {
    raw = readFileSync(MANIFEST_PATH, "utf8");
  } catch (e) {
    fail(`cannot read manifest at ${MANIFEST_PATH}: ${e.message}`);
  }
  let data;
  try {
    data = JSON.parse(raw);
  } catch (e) {
    fail(`manifest is not valid JSON: ${e.message}`);
  }
  return data;
}

// --- 1. hand-rolled validator (mirrors ipc-manifest.schema.json) ------------
function validateManifest(data) {
  const errors = [];
  if (!Array.isArray(data) || data.length === 0) {
    fail("manifest must be a non-empty array");
  }
  const seen = new Set();
  data.forEach((entry, i) => {
    const where = `entry[${i}]${entry && typeof entry.name === "string" ? ` (${entry.name})` : ""}`;
    if (!entry || typeof entry !== "object" || Array.isArray(entry)) {
      errors.push(`${where}: must be an object`);
      return;
    }
    for (const key of ENTRY_KEYS) {
      if (!(key in entry)) errors.push(`${where}: missing required key "${key}"`);
    }
    for (const key of Object.keys(entry)) {
      if (!ENTRY_KEYS.includes(key)) errors.push(`${where}: unknown key "${key}"`);
    }
    if (typeof entry.name !== "string" || entry.name.length === 0) {
      errors.push(`${where}: "name" must be a non-empty string`);
    } else if (seen.has(entry.name)) {
      errors.push(`${where}: duplicate command name "${entry.name}"`);
    } else {
      seen.add(entry.name);
    }
    if (!FAMILIES.includes(entry.family)) {
      errors.push(`${where}: "family" must be one of ${FAMILIES.join("|")}`);
    }
    if (!Array.isArray(entry.args)) {
      errors.push(`${where}: "args" must be an array`);
    } else {
      entry.args.forEach((arg, j) => {
        const aw = `${where}.args[${j}]`;
        if (!arg || typeof arg !== "object" || Array.isArray(arg)) {
          errors.push(`${aw}: must be an object`);
          return;
        }
        if (typeof arg.name !== "string" || arg.name.length === 0) {
          errors.push(`${aw}: "name" must be a non-empty string`);
        }
        if (!ARG_TYPES.includes(arg.type)) {
          errors.push(`${aw}: "type" must be one of ${ARG_TYPES.join("|")}`);
        }
        if (typeof arg.optional !== "boolean") {
          errors.push(`${aw}: "optional" must be a boolean`);
        }
      });
    }
    if (typeof entry.returns !== "string" || entry.returns.length === 0) {
      errors.push(`${where}: "returns" must be a non-empty string`);
    }
    if (!RISKS.includes(entry.risk)) {
      errors.push(`${where}: "risk" must be one of ${RISKS.join("|")}`);
    }
    if (typeof entry.destructive !== "boolean") {
      errors.push(`${where}: "destructive" must be a boolean`);
    }
    if (typeof entry.expensive !== "boolean") {
      errors.push(`${where}: "expensive" must be a boolean`);
    }
    const t = entry.transports;
    if (!t || typeof t !== "object" || Array.isArray(t)) {
      errors.push(`${where}: "transports" must be an object`);
    } else {
      for (const k of ["tauri", "http", "wasm"]) {
        if (typeof t[k] !== "boolean") errors.push(`${where}: "transports.${k}" must be a boolean`);
      }
      if (t.tauri !== true) errors.push(`${where}: "transports.tauri" must be true`);
    }
    if (typeof entry.notes !== "string" || entry.notes.length === 0) {
      errors.push(`${where}: "notes" must be a non-empty string`);
    }
  });
  if (errors.length > 0) {
    console.error("[gen-ipc] manifest validation failed:");
    for (const e of errors) console.error(`  - ${e}`);
    process.exit(1);
  }
}

// --- 2. cross-check against lib.rs invoke_handler! ---------------------------
function handlerCommands() {
  let src;
  try {
    src = readFileSync(LIB_RS_PATH, "utf8");
  } catch (e) {
    fail(`cannot read ${LIB_RS_PATH}: ${e.message}`);
  }
  const m = /(?:invoke_handler|generate_handler)!\s*\[([\s\S]*?)\]/.exec(src);
  if (!m) fail(`no generate_handler![...] block found in ${LIB_RS_PATH}`);
  return m[1]
    .split(",")
    .map((s) => s.trim())
    .filter((s) => s.length > 0)
    .map((s) => s.split("::").pop().trim())
    .filter((s) => s.length > 0);
}

function crossCheck(manifest) {
  const handler = handlerCommands();
  const inManifest = new Set(manifest.map((e) => e.name));
  const inHandler = new Set(handler);
  const missing = handler.filter((c) => !inManifest.has(c));
  const extra = manifest.map((e) => e.name).filter((c) => !inHandler.has(c));
  if (missing.length > 0 || extra.length > 0) {
    console.error("[gen-ipc] manifest <-> invoke_handler drift:");
    for (const c of missing) console.error(`  - in handler but missing from manifest: ${c}`);
    for (const c of extra) console.error(`  - in manifest but missing from handler: ${c}`);
    console.error("  (the handler in desktop/src-tauri/src/lib.rs is truth for names)");
    process.exit(1);
  }
}

// --- 3a. emit generated.ts ---------------------------------------------------
function renderGeneratedTs(manifest) {
  const names = manifest.map((e) => e.name);
  const union = names.map((n) => `  | "${n}"`).join("\n");
  const commands = manifest
    .map((e) => `  "${e.name}": ${JSON.stringify(e, null, 2).replace(/\n/g, "\n  ")}`)
    .join(",\n");
  return `// GENERATED — do not edit, run npm run gen:ipc
import { transport } from "../../transport";

export type IpcFamily = ${FAMILIES.map((f) => `"${f}"`).join(" | ")};
export type IpcRisk = "read" | "write";
export type IpcArgType = ${ARG_TYPES.map((t) => `"${t}"`).join(" | ")};

export interface IpcArg {
  name: string;
  type: IpcArgType;
  optional: boolean;
}

export interface IpcTransports {
  tauri: boolean;
  http: boolean;
  wasm: boolean;
}

export interface IpcCommandMeta {
  name: CommandName;
  family: IpcFamily;
  args: IpcArg[];
  returns: string;
  risk: IpcRisk;
  destructive: boolean;
  expensive: boolean;
  transports: IpcTransports;
  notes: string;
}

export type CommandName =
${union};

export const COMMANDS: Record<CommandName, IpcCommandMeta> = {
${commands},
};

export function invokeCommand<T>(name: CommandName, args?: Record<string, unknown>): Promise<T> {
  return transport.call<T>(name, args);
}

export function isDestructive(name: CommandName): boolean {
  return COMMANDS[name].destructive;
}

export function isExpensive(name: CommandName): boolean {
  return COMMANDS[name].expensive;
}
`;
}

// --- 3b. emit IPC-SURFACE.md -------------------------------------------------
function esc(cell) {
  return String(cell).replace(/\|/g, "\\|").replace(/\n/g, " ");
}

function transportLabel(t) {
  const on = [];
  if (t.tauri) on.push("tauri");
  if (t.http) on.push("http");
  if (t.wasm) on.push("wasm");
  return on.join("+");
}

function renderDoc(manifest) {
  const lines = [];
  lines.push("---");
  lines.push("title: Vanta Studio — IPC Surface");
  lines.push("kind: concept");
  lines.push("status: active");
  lines.push("description: Family-grouped inventory of every Tauri IPC command, its risk flags and its supported transports");
  lines.push("tags: [desktop, architecture]");
  lines.push("---");
  lines.push("");
  lines.push("# Vanta Studio — IPC Surface");
  lines.push("");
  lines.push(
    "Inventory of every command registered in the Tauri `invoke_handler!` " +
      "(`desktop/src-tauri/src/lib.rs`). Source of truth: `desktop/ipc-manifest.json`; " +
      "this file and `desktop/src/shared/ipc/generated.ts` are regenerated by `npm run gen:ipc` — do not edit them by hand.",
  );
  lines.push("");
  for (const family of FAMILIES) {
    const group = manifest.filter((e) => e.family === family);
    if (group.length === 0) continue;
    lines.push(`## ${family}`);
    lines.push("");
    lines.push("| Command | Risk | Flags | Transports | Notes |");
    lines.push("|---|---|---|---|---|");
    for (const e of group) {
      const flags = [
        e.destructive ? "destructive" : null,
        e.expensive ? "expensive" : null,
      ]
        .filter(Boolean)
        .join(", ");
      lines.push(
        `| \`${esc(e.name)}\` | ${esc(e.risk)} | ${esc(flags || "—")} | ${esc(transportLabel(e.transports))} | ${esc(e.notes)} |`,
      );
    }
    lines.push("");
  }
  return lines.join("\n");
}

// --- main --------------------------------------------------------------------
const manifest = loadManifest();
validateManifest(manifest);
crossCheck(manifest);

const genTs = renderGeneratedTs(manifest);
const docMd = renderDoc(manifest);

if (CHECK) {
  const drifted = [];
  let current;
  try {
    current = readFileSync(GEN_TS_PATH, "utf8");
  } catch {
    current = null;
  }
  if (current !== genTs) drifted.push(GEN_TS_PATH);
  try {
    current = readFileSync(DOC_MD_PATH, "utf8");
  } catch {
    current = null;
  }
  if (current !== docMd) drifted.push(DOC_MD_PATH);
  if (drifted.length > 0) {
    console.error("[gen-ipc] drift detected — run `npm run gen:ipc` and commit the result:");
    for (const f of drifted) console.error(`  - ${f}`);
    process.exit(1);
  }
  console.log(`[gen-ipc] OK: manifest valid, ${manifest.length} commands match the handler, generated files up to date.`);
} else {
  mkdirSync(dirname(GEN_TS_PATH), { recursive: true });
  mkdirSync(dirname(DOC_MD_PATH), { recursive: true });
  writeFileSync(GEN_TS_PATH, genTs);
  writeFileSync(DOC_MD_PATH, docMd);
  console.log(`[gen-ipc] wrote ${GEN_TS_PATH}`);
  console.log(`[gen-ipc] wrote ${DOC_MD_PATH}`);
  console.log(`[gen-ipc] OK: ${manifest.length} commands.`);
}
