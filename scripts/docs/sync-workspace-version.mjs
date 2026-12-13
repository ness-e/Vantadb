#!/usr/bin/env node
// scripts/docs/sync-workspace-version.mjs
//
// PURPOSE (FIND-379, FIND-230)
//   Synchronize all version-coupled manifests and documentation across the
//   monorepo to match `[workspace.package] version` from the root Cargo.toml.
//
// TRACKED TARGETS
//   1. vantadb/ts/package.json: top-level "version"
//   2. server.json: top-level "version" (preserves 2-space formatting + trailing newline)
//   3. docs/api/openapi.yaml: `  version: "<version>"` under `info:`
//   4. docs/api/MCP.md: `Current MCP implementation version: <version>`
//   5. All 9 integrations/*/pyproject.toml:
//      dependency upper bound "vantadb-py>=X.Y.Z,<0.N.0" -> "<0.{minor+1}.0"
//   6. docs/api/SURFACE_MANIFEST.md: header "workspace version: <version>"
//      (and regenerates via gen-surface-manifest.mjs --write when --write is set)
//   7. release-manifest.json: "version" and "tag" (FIND-342: single source of
//      truth for post-release verification - its own comment says to bump
//      version/tag with each core release)
//   8. vantadb/ts/package-lock.json: root "version" (2 places: root and
//      packages[""]). The lockfile ships inside the published npm tarball.
//   9. Cargo.toml [workspace.dependencies]: literal "version" requirements of
//      the internal path deps `vantadb` and `vanta-memory` (FIND-468). Members
//      inherit them via `dep = { workspace = true }` (Cargo Book, workspaces:
//      https://doc.rust-lang.org/cargo/reference/workspaces.html), so this
//      single table is where their publishable version requirement lives.
//
// USAGE / EXIT CODES
//   node scripts/docs/sync-workspace-version.mjs [--check]  (default)
//     0 = all manifests match Cargo.toml workspace version
//     1 = drift detected (lists out-of-sync files)
//   node scripts/docs/sync-workspace-version.mjs --write
//     updates all drifted manifests on disk
//     0 = every drifted manifest was rewritten, re-verified, and doc surfaces regenerated
//     1 = at least one transform missed (file left drifted), write failed, or
//         gen-surface/gen-index regeneration failed (FIND-468, FIND-639) —
//         fail-closed so a silent regex miss or broken surface cannot ship
//   node scripts/docs/sync-workspace-version.mjs --self-test
//     in-memory assertions on version extraction & transformation logic; exits 0
//   2 = unrecoverable error (e.g. root Cargo.toml unreadable)

import { readFileSync, writeFileSync, existsSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { ROOT, abs } from "./lib.mjs";

export const INTEGRATION_PACKAGES = [
  "crewai",
  "dspy",
  "haystack",
  "langchain",
  "letta",
  "llamaindex",
  "mem0",
  "ollama",
  "openai",
];

// ------------------------------------------------------------------ parsers

export function matchAllOccurrences(text, globalRegex) {
  const matches = [...String(text).matchAll(globalRegex)].map((m) => m[1]);
  if (matches.length === 0) return null;
  return matches.every((v) => v === matches[0]) ? matches[0] : matches.join(", ");
}

export function parseTomlSectionVersions(text, sectionHeader) {
  const lines = String(text).split(/\r?\n/);
  const found = [];
  let inSection = false;
  for (const rawLine of lines) {
    const line = rawLine.trim();
    if (line.startsWith("[")) {
      inSection = line === sectionHeader;
      continue;
    }
    if (inSection) {
      const m = line.match(/^version\s*=\s*"([^"]+)"/);
      if (m) found.push(m[1]);
    }
  }
  if (found.length === 0) return null;
  return found.every((v) => v === found[0]) ? found[0] : found.join(", ");
}

export function transformTomlSectionVersion(text, sectionHeader, newVersion) {
  const escaped = sectionHeader.replace(/[[\].]/g, "\\$&");
  const sectionRe = new RegExp(
    `(^\\s*${escaped}\\s*\\r?\\n(?:(?!\\s*\\[)[^\\r\\n]*(?:\\r?\\n|$))*)`,
    "gm",
  );
  return String(text).replace(sectionRe, (block) =>
    block.replace(/^(\s*version\s*=\s*)"[^"]+"/gm, `$1"${newVersion}"`),
  );
}

export function parseWorkspaceVersion(cargoToml) {
  return parseTomlSectionVersions(cargoToml, "[workspace.package]");
}

export function parsePackageVersion(text) {
  try {
    const v = JSON.parse(text)?.version;
    if (typeof v !== "string" || v.length === 0) return null;
    return matchAllOccurrences(text, /^\s*"version":\s*"([^"]+)"/gm) ?? v;
  } catch {
    return null;
  }
}

export function parseOpenApiVersion(text) {
  return matchAllOccurrences(text, /^  version:\s*"([^"]+)"/gm);
}

export function parseMcpVersion(text) {
  return matchAllOccurrences(text, /Current MCP implementation version:\s*`?v?([^\s`\r\n]+)`?/g);
}

export function parsePyprojectUpperBound(text) {
  return matchAllOccurrences(text, /['"]vantadb-py>=[^,'"]+,(<0\.\d+\.0)['"]/g);
}

export function parseSurfaceManifestVersion(text) {
  return matchAllOccurrences(text, /workspace version:\s*([^\s*)]+)/g);
}

export function getPyprojectExpectedBound(newVersion) {
  const [majorStr, minorStr] = newVersion.split(".");
  const major = parseInt(majorStr, 10);
  const minor = parseInt(minorStr, 10);
  const nextMinor = minor + 1;
  return major === 0 ? `<0.${nextMinor}.0` : `<${major + 1}.0.0`;
}

// -------------------------------------------------------------- transformers

export function transformPackageJson(text, newVersion) {
  return text.replace(/^(\s*"version":\s*)"[^"]+"/gm, `$1"${newVersion}"`);
}

export function transformServerJson(text, newVersion) {
  try {
    const parsed = JSON.parse(text);
    parsed.version = newVersion;
    return JSON.stringify(parsed, null, 2) + "\n";
  } catch {
    return text.replace(/^(\s*"version":\s*)"[^"]+"/gm, `$1"${newVersion}"`);
  }
}

export function transformOpenApiYaml(text, newVersion) {
  return text.replace(/^(  version:\s*)"[^"]*"/gm, `$1"${newVersion}"`);
}

export function transformMcpMd(text, newVersion) {
  return text.replace(
    /(Current MCP implementation version:\s*)(`?v?)([\d.]+)(`?)/g,
    (match, prefix, vPrefix, oldVer, backtick) => `${prefix}${vPrefix}${newVersion}${backtick}`,
  );
}

export const PROVIDER_PACKAGES = ["openai", "ollama", "litellm"];

export function parsePyprojectVersionAndBound(text) {
  const ver = parseTomlSectionVersions(text, "[project]");
  const bound = parsePyprojectUpperBound(text);
  if (!ver || !bound) return null;
  return `${ver} (${bound})`;
}

export function transformPyprojectToml(text, newVersion) {
  const newBound = getPyprojectExpectedBound(newVersion);
  return transformTomlSectionVersion(text, "[project]", newVersion).replace(
    /(['"]vantadb-py>=[^,'"]+,)<0\.\d+\.0(['"])/g,
    `$1${newBound}$2`,
  );
}

export function parseCargoPkgVersion(text) {
  return parseTomlSectionVersions(text, "[package]");
}

export function transformCargoPkgToml(text, newVersion) {
  return transformTomlSectionVersion(text, "[package]", newVersion);
}

// Standalone Cargo.lock (FIND-959): crates that are NOT workspace members
// (providers/*, vantadb/native) carry their own lock. Their Cargo.toml is
// synced above, but the lock keeps the OLD own-package version, and CI
// compiles them with --locked, so the drift only surfaces 40 min into CI.
// The check is the own-package entry's version vs the workspace version;
// the transform rewrites only that entry's version line (path crates have
// no checksum in the lock, so the textual bump is the whole sync).
export function parseLockOwnVersion(text, crateName) {
  for (const block of text.split("[[package]]")) {
    if (!new RegExp(`^name = "${crateName}"$`, "m").test(block)) continue;
    const m = /^version = "([^"]+)"/m.exec(block);
    return m ? m[1] : null;
  }
  return null;
}

export function transformLockVersion(text, crateName, newVersion) {
  return text.replace(
    new RegExp(`(\\[\\[package\\]\\]\\nname = "${crateName}"\\nversion = )"[^"]+"`),
    `$1"${newVersion}"`,
  );
}

export function transformSurfaceManifest(text, newVersion) {
  return text.replace(/(workspace version:\s*)[^\s*)]+/g, `$1${newVersion}`);
}

// release-manifest.json (FIND-342) es la fuente de verdad de la verificacion
// post-release: su propio comentario dice "Bump version/tag with each core
// release". Sin esto, el tag v0.9.0 llevaba un manifiesto describiendo la
// v0.8.0.
export function parseReleaseManifestVersionAndTag(text) {
  const ver = matchAllOccurrences(text, /^\s*"version":\s*"([^"]+)"/gm);
  const tag = matchAllOccurrences(text, /^\s*"tag":\s*"([^"]+)"/gm);
  if (!ver || !tag) return null;
  return `${ver} (${tag})`;
}

export function transformReleaseManifest(text, newVersion) {
  return String(text)
    .replace(/^(\s*"version":\s*)"[^"]+"/gm, `$1"${newVersion}"`)
    .replace(/^(\s*"tag":\s*)"v[^"]+"/gm, `$1"v${newVersion}"`);
}

// El lockfile de npm viaja dentro del tarball publicado: su "version" raiz
// (2 sitios: raiz y packages[""]) debe coincidir con package.json. npm ci
// tolera el desajuste y ningun gate lo comprueba, pero publicar un
// lockfile que dice 0.8.0 en un release 0.9.0 es drift.
//
// FIND-479: las dos versiones propias se leen por CLAVE, no contando
// apariciones de `"version":`. En `package-lock.json` la raiz del proyecto es
// `packages[""]` (npm docs: `packages` "maps package locations to an object
// containing the information about that package. The root project is
// typically listed with a key of `""`"); su vecino en el texto puede ser
// cualquier dependencia.
function nodeLockOwnVersions(text) {
  let lock;
  try {
    lock = JSON.parse(String(text));
  } catch {
    return null;
  }
  if (!lock || typeof lock !== "object") return null;
  const own = [lock.version, lock.packages?.[""]?.version].filter(
    (v) => typeof v === "string" && v.length > 0,
  );
  return own.length === 0 ? null : own;
}

export function parseNodeLockVersion(text) {
  const own = nodeLockOwnVersions(text);
  if (own === null) return null;
  return own.every((v) => v === own[0]) ? own[0] : own.join(", ");
}

export function transformNodeLockJson(text, newVersion) {
  let lock;
  try {
    lock = JSON.parse(String(text));
  } catch {
    // Un lockfile ilegible se deja intacto: el loop principal re-parsea el
    // resultado y falla cerrado (FIND-468), asi que nunca se escribe a medias.
    return String(text);
  }
  if (!lock || typeof lock !== "object") return String(text);
  if (typeof lock.version === "string") lock.version = newVersion;
  const ownEntry = lock.packages?.[""];
  if (ownEntry && typeof ownEntry === "object") ownEntry.version = newVersion;
  // Re-serializar es seguro para lockfileVersion 3: npm escribe 2 espacios +
  // newline final, y el round-trip es byte-identico (medido sobre los dos
  // locks del repo, 111 KB y 237 KB).
  return JSON.stringify(lock, null, 2) + "\n";
}

export function parseNodeCargoVersion(text) {
  const pkgVer = parseCargoPkgVersion(text);
  const depVer = matchAllOccurrences(text, /^vanta-memory\s*=\s*\{[^}]*version\s*=\s*"([^"]+)"/gm);
  if (!pkgVer || !depVer) return null;
  return pkgVer === depVer && !pkgVer.includes(", ")
    ? pkgVer
    : `${pkgVer} (vanta-memory=${depVer})`;
}

export function transformNodeCargoToml(text, newVersion) {
  return transformCargoPkgToml(text, newVersion).replace(
    /^(vanta-memory\s*=\s*\{[^}]*version\s*=\s*)"[^"]+"/gm,
    `$1"${newVersion}"`,
  );
}

// FIND-468: los path-deps internos publicables (`vantadb`, `vanta-memory`)
// llevan un requisito de version literal en [workspace.dependencies] del
// Cargo.toml raiz — los miembros los heredan con `dep = { workspace = true }`
// (Cargo Book, workspaces). Ese requisito tiene que seguir a la version del
// workspace, porque el path dep local debe SATISFACERLO: si el workspace pasa
// a 0.10.0 y el requisito sigue en 0.9.0, cargo no resuelve el workspace
// entero ("failed to select a version for the requirement `vantadb = ^0.9.0`").
// release-plz no lo actualiza, porque vanta-memory esta en hold
// (`release = false`) y por tanto no se procesa.
export const WORKSPACE_DEP_TARGETS = ["vantadb", "vanta-memory"];

export function parseWorkspaceInternalDeps(text, names = WORKSPACE_DEP_TARGETS) {
  const found = [];
  for (const name of names) {
    const re = new RegExp(`^${name}\\s*=\\s*\\{[^}]*version\\s*=\\s*"([^"]+)"`, "gm");
    const ver = matchAllOccurrences(text, re);
    if (!ver) return null;
    found.push(ver);
  }
  return found.every((v) => v === found[0] && !v.includes(", "))
    ? found[0]
    : names.map((n, i) => `${n}=${found[i]}`).join(" ");
}

export function transformWorkspaceInternalDeps(text, newVersion, names = WORKSPACE_DEP_TARGETS) {
  let out = String(text);
  for (const name of names) {
    const re = new RegExp(`^(${name}\\s*=\\s*\\{[^}]*version\\s*=\\s*)"[^"]+"`, "gm");
    out = out.replace(re, `$1"${newVersion}"`);
  }
  return out;
}

export const REGEN_SCRIPTS = [
  {
    label: "gen-surface-manifest.mjs",
    relPath: "scripts/docs/gen-surface-manifest.mjs",
    successMsg: "Regenerated docs/api/SURFACE_MANIFEST.md via gen-surface-manifest.mjs --write",
  },
  {
    label: "gen-index.mjs",
    relPath: "scripts/docs/gen-index.mjs",
    successMsg: "Regenerated docs/index.md and llms.txt via gen-index.mjs --write",
  },
];

export function runRegenerationSteps({
  execFn = (scriptPath) =>
    execFileSync(process.execPath, [scriptPath, "--write"], { stdio: "inherit" }),
  existsFn = existsSync,
  resolveFn = abs,
  log = console.log,
  errorLog = console.error,
} = {}) {
  let regenFailures = 0;
  for (const step of REGEN_SCRIPTS) {
    const scriptPath = resolveFn(step.relPath);
    if (!existsFn(scriptPath)) {
      regenFailures++;
      errorLog(`ERROR: ${step.label} not found at ${scriptPath}`);
      continue;
    }
    try {
      execFn(scriptPath, step);
      log(step.successMsg);
    } catch (e) {
      regenFailures++;
      errorLog(`ERROR: ${step.label} --write invocation failed: ${e.message}`);
    }
  }
  return regenFailures;
}

// --------------------------------------------------------------- evaluation

export function buildTargetSpecs(workspaceVersion) {
  const expectedBound = getPyprojectExpectedBound(workspaceVersion);
  const specs = [
    {
      name: "vantadb/ts/package.json",
      relPath: "vantadb/ts/package.json",
      expected: workspaceVersion,
      parse: parsePackageVersion,
      transform: transformPackageJson,
    },
    {
      name: "vantadb/native/Cargo.toml",
      relPath: "vantadb/native/Cargo.toml",
      expected: workspaceVersion,
      parse: parseNodeCargoVersion,
      transform: transformNodeCargoToml,
    },
    {
      name: "server.json",
      relPath: "server.json",
      expected: workspaceVersion,
      parse: parsePackageVersion,
      transform: transformServerJson,
    },
    {
      name: "docs/api/openapi.yaml",
      relPath: "docs/api/openapi.yaml",
      expected: workspaceVersion,
      parse: parseOpenApiVersion,
      transform: transformOpenApiYaml,
    },
    {
      name: "docs/api/MCP.md",
      relPath: "docs/api/MCP.md",
      expected: workspaceVersion,
      parse: parseMcpVersion,
      transform: transformMcpMd,
    },
  ];

  for (const pkg of INTEGRATION_PACKAGES) {
    specs.push({
      name: `integrations/${pkg}/pyproject.toml`,
      relPath: `integrations/${pkg}/pyproject.toml`,
      expected: `${workspaceVersion} (${expectedBound})`,
      parse: parsePyprojectVersionAndBound,
      transform: transformPyprojectToml,
    });
  }

  for (const prov of PROVIDER_PACKAGES) {
    specs.push({
      name: `providers/${prov}/Cargo.toml`,
      relPath: `providers/${prov}/Cargo.toml`,
      expected: workspaceVersion,
      parse: parseCargoPkgVersion,
      transform: transformCargoPkgToml,
    });
  }

  // FIND-959: standalone locks of the crates whose version IS the workspace
  // version (providers/* + vantadb/native). Deliberately excluded: root
  // Cargo.lock (workspace lock, maintained by cargo itself), fuzz/ (own
  // version 0.0.0 by design) and vantadb/wasm/threads-kernel/ (own 0.1.0).
  for (const [crateDir, crateName] of [
    ["providers/openai", "vantadb-openai"],
    ["providers/ollama", "vantadb-ollama"],
    ["providers/litellm", "vantadb-litellm"],
    ["vantadb/native", "vantadb-node"],
  ]) {
    specs.push({
      name: `${crateDir}/Cargo.lock`,
      relPath: `${crateDir}/Cargo.lock`,
      expected: workspaceVersion,
      parse: (content) => parseLockOwnVersion(content, crateName),
      transform: (content, newVersion) => transformLockVersion(content, crateName, newVersion),
    });
  }

  specs.push({
    name: "docs/api/SURFACE_MANIFEST.md",
    relPath: "docs/api/SURFACE_MANIFEST.md",
    expected: workspaceVersion,
    parse: parseSurfaceManifestVersion,
    transform: transformSurfaceManifest,
  });

  specs.push({
    name: "release-manifest.json",
    relPath: "release-manifest.json",
    expected: `${workspaceVersion} (v${workspaceVersion})`,
    parse: parseReleaseManifestVersionAndTag,
    transform: transformReleaseManifest,
  });

  specs.push({
    name: "vantadb/ts/package-lock.json",
    relPath: "vantadb/ts/package-lock.json",
    expected: workspaceVersion,
    parse: parseNodeLockVersion,
    transform: transformNodeLockJson,
  });

  specs.push({
    name: "Cargo.toml [workspace.dependencies]",
    relPath: "Cargo.toml",
    expected: workspaceVersion,
    parse: parseWorkspaceInternalDeps,
    transform: transformWorkspaceInternalDeps,
  });

  return specs;
}

// ---------------------------------------------------------------- self-test

export function selfTest() {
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

  // 1. Cargo.toml workspace version extraction
  check("parseWorkspaceVersion: extracts [workspace.package] version", () => {
    const toml =
      '[package]\nname = "foo"\nversion = "9.9.9"\n[workspace.package]\nversion = "0.8.0"\n';
    assert(parseWorkspaceVersion(toml) === "0.8.0", `got ${parseWorkspaceVersion(toml)}`);
  });

  // 2. package.json extraction & transform
  check("package.json: transforms version 0.8.0 -> 0.9.0", () => {
    const fixture = '{\n  "name": "vantadb",\n  "version": "0.8.0",\n  "type": "module"\n}\n';
    const out = transformPackageJson(fixture, "0.9.0");
    assert(parsePackageVersion(out) === "0.9.0", `parse failed, got ${parsePackageVersion(out)}`);
    assert(out.includes('"version": "0.9.0"'), "missing version string");
  });

  // 3. server.json extraction & transform (preserving 2-space formatting + newline)
  check("server.json: transforms version 0.8.0 -> 0.9.0 preserving formatting", () => {
    const fixture = '{\n  "name": "vantadb",\n  "version": "0.8.0"\n}\n';
    const out = transformServerJson(fixture, "0.9.0");
    assert(parsePackageVersion(out) === "0.9.0", `parse failed: ${out}`);
    assert(out.endsWith("\n"), "must end with newline");
    assert(out === '{\n  "name": "vantadb",\n  "version": "0.9.0"\n}\n', "exact formatting match");
  });

  // 4. openapi.yaml extraction & transform
  check("openapi.yaml: transforms info.version 0.8.0 -> 0.9.0", () => {
    const fixture = 'openapi: "3.1.0"\ninfo:\n  title: VantaDB\n  version: "0.8.0"\n';
    const out = transformOpenApiYaml(fixture, "0.9.0");
    assert(parseOpenApiVersion(out) === "0.9.0", `got ${parseOpenApiVersion(out)}`);
    assert(out.includes('  version: "0.9.0"'), "expected indented version");
  });

  // 5. MCP.md extraction & transform (bare version and `v...` formatted version)
  check("MCP.md: transforms implementation version 0.8.0 -> 0.9.0 (bare)", () => {
    const fixture = "# Header\n\nCurrent MCP implementation version: 0.8.0\n\nBody";
    const out = transformMcpMd(fixture, "0.9.0");
    assert(parseMcpVersion(out) === "0.9.0", `got ${parseMcpVersion(out)}`);
    assert(out.includes("Current MCP implementation version: 0.9.0"), `output mismatch: ${out}`);
  });

  check("MCP.md: transforms implementation version `v0.8.0` -> `v0.9.0`", () => {
    const fixture = "# Header\n\nCurrent MCP implementation version: `v0.8.0`\n\nBody";
    const out = transformMcpMd(fixture, "0.9.0");
    assert(parseMcpVersion(out) === "0.9.0", `got ${parseMcpVersion(out)}`);
    assert(out.includes("Current MCP implementation version: `v0.9.0`"), `output mismatch: ${out}`);
  });

  // 6. pyproject.toml upper bound transform: <0.9.0 -> <0.10.0 for 0.9.0
  check("pyproject.toml: transforms vantadb-py upper bound <0.9.0 -> <0.10.0", () => {
    const fixture = 'dependencies = [\n    "vantadb-py>=0.6.1,<0.9.0",\n    "dspy>=2.6,<3",\n]\n';
    const out = transformPyprojectToml(fixture, "0.9.0");
    assert(parsePyprojectUpperBound(out) === "<0.10.0", `got ${parsePyprojectUpperBound(out)}`);
    assert(out.includes('"vantadb-py>=0.6.1,<0.10.0"'), `output mismatch: ${out}`);
  });

  check("pyproject.toml: preserves lower bound 0.5.0 when updating upper bound", () => {
    const fixture = 'dependencies = [\n    "vantadb-py>=0.5.0,<0.9.0",\n    "openai>=1.0,<2",\n]\n';
    const out = transformPyprojectToml(fixture, "0.9.0");
    assert(parsePyprojectUpperBound(out) === "<0.10.0", `got ${parsePyprojectUpperBound(out)}`);
    assert(out.includes('"vantadb-py>=0.5.0,<0.10.0"'), `output mismatch: ${out}`);
  });

  // 7. SURFACE_MANIFEST.md header transform
  check("SURFACE_MANIFEST.md: transforms header workspace version", () => {
    const fixture = "> **workspace version: 0.8.0** (source: root `Cargo.toml`).\n";
    const out = transformSurfaceManifest(fixture, "0.9.0");
    assert(parseSurfaceManifestVersion(out) === "0.9.0", `got ${parseSurfaceManifestVersion(out)}`);
    assert(out.includes("workspace version: 0.9.0"), `output mismatch: ${out}`);
  });

  // 8. release-manifest.json: version + tag
  check("release-manifest.json: transforms version and tag together", () => {
    const fixture = '{\n  "version": "0.8.0",\n  "tag": "v0.8.0",\n  "github": {}\n}\n';
    const out = transformReleaseManifest(fixture, "0.9.0");
    assert(
      parseReleaseManifestVersionAndTag(out) === "0.9.0 (v0.9.0)",
      `got ${parseReleaseManifestVersionAndTag(out)}`,
    );
    assert(out.includes('"tag": "v0.9.0"'), "tag not bumped");
  });

  // 9. vantadb/ts/package-lock.json: solo raiz y packages[""], no las deps
  check("package-lock.json: bumps root version twice, leaves dependency versions", () => {
    const fixture =
      '{\n  "name": "vantadb",\n  "version": "0.8.0",\n  "packages": {\n    "": {\n      "name": "vantadb",\n      "version": "0.8.0"\n    },\n    "node_modules/dep": {\n      "version": "0.8.0"\n    }\n  }\n}\n';
    const out = transformNodeLockJson(fixture, "0.9.0");
    assert(parseNodeLockVersion(out) === "0.9.0", `got ${parseNodeLockVersion(out)}`);
    assert(out.includes('"version": "0.9.0",\n  "packages"'), "root version not bumped");
    assert(out.includes('"version": "0.9.0"\n    }'), 'packages[""] version not bumped');
    assert(
      out.includes('"node_modules/dep": {\n      "version": "0.8.0"'),
      "dependency version was touched",
    );
  });

  // 9b. FIND-479: la identidad de una entrada del lockfile es su CLAVE
  // (`packages[""]` es el proyecto raiz, npm docs: `packages` "maps package
  // locations to an object"), no su posicion en el texto. Con un contador
  // posicional, un `packages` reordenado escribe la version del workspace en
  // la dependencia que ocupe el segundo lugar y deja el propio paquete atras.
  check('package-lock.json: bumps by key when a dependency precedes packages[""]', () => {
    const reordered =
      '{\n  "name": "vantadb",\n  "version": "0.8.0",\n  "packages": {\n    "../vantadb-node": {\n      "version": "0.8.0"\n    },\n    "": {\n      "name": "vantadb",\n      "version": "0.8.0"\n    },\n    "node_modules/dep": {\n      "version": "0.7.0"\n    }\n  }\n}\n';
    assert(parseNodeLockVersion(reordered) === "0.8.0", `got ${parseNodeLockVersion(reordered)}`);
    const out = transformNodeLockJson(reordered, "0.9.0");
    assert(parseNodeLockVersion(out) === "0.9.0", `got ${parseNodeLockVersion(out)}`);
    assert(
      out.includes('"": {\n      "name": "vantadb",\n      "version": "0.9.0"'),
      'packages[""] not bumped',
    );
    assert(
      !out.includes('"../vantadb-node": {\n      "version": "0.9.0"'),
      "dependency version was overwritten (positional counter, not key)",
    );
  });

  check('package-lock.json: leaves dependency versions alone when root "version" is absent', () => {
    const noRoot =
      '{\n  "name": "vantadb",\n  "packages": {\n    "": {\n      "version": "0.8.0"\n    },\n    "node_modules/dep": {\n      "version": "0.8.0"\n    }\n  }\n}\n';
    const out = transformNodeLockJson(noRoot, "0.9.0");
    assert(
      !out.includes('"node_modules/dep": {\n      "version": "0.9.0"'),
      "dependency version was overwritten (positional counter, not key)",
    );
    assert(out.includes('"": {\n      "version": "0.9.0"'), 'packages[""] not bumped');
    assert(parseNodeLockVersion(out) === "0.9.0", `got ${parseNodeLockVersion(out)}`);
  });

  check(
    "package-lock.json: malformed lockfile is returned untouched (never a partial bump)",
    () => {
      const broken = '{\n  "name": "vantadb",\n  "version": "0.8.0",\n  "packages": {\n';
      assert(transformNodeLockJson(broken, "0.9.0") === broken, "malformed lockfile was rewritten");
    },
  );

  // 10. Cargo.toml raiz: los requisitos literales de los path-deps internos
  // en [workspace.dependencies] deben seguir al workspace (FIND-468: los
  // miembros los heredan via `dep = { workspace = true }`).
  check("Cargo.toml [workspace.dependencies]: bumps internal path-dep requirements", () => {
    const fixture =
      '[workspace.dependencies]\nvantadb = { path = ".", version = "0.8.0", default-features = false }\nvanta-memory = { path = "vanta-memory", version = "0.8.0", default-features = false }\nserde = "1.0"\n';
    const out = transformWorkspaceInternalDeps(fixture, "0.9.0");
    assert(parseWorkspaceInternalDeps(out) === "0.9.0", `got ${parseWorkspaceInternalDeps(out)}`);
    assert(out.includes('vantadb = { path = ".", version = "0.9.0"'), `output mismatch: ${out}`);
    assert(
      out.includes('vanta-memory = { path = "vanta-memory", version = "0.9.0"'),
      `output mismatch: ${out}`,
    );
  });

  check("Cargo.toml [workspace.dependencies]: reports drift when reqs disagree", () => {
    const fixture =
      '[workspace.dependencies]\nvantadb = { path = ".", version = "0.9.0" }\nvanta-memory = { path = "vanta-memory", version = "0.8.0" }\n';
    const got = parseWorkspaceInternalDeps(fixture);
    assert(got === "vantadb=0.9.0 vanta-memory=0.8.0", `got ${got}`);
  });

  // 11. FIND-639: validate every own-package/workspace version occurrence (never third-party deps)
  check(
    "second occurrence: detects drift when a second own-package version occurrence disagrees",
    () => {
      const lockDriftedSecond =
        '{\n  "name": "vantadb",\n  "version": "0.9.0",\n  "packages": {\n    "": {\n      "name": "vantadb",\n      "version": "0.8.0"\n    },\n    "node_modules/dep": {\n      "version": "0.7.0"\n    }\n  }\n}\n';
      assert(
        parseNodeLockVersion(lockDriftedSecond) !== "0.9.0",
        `package-lock.json second occurrence drift missed: got ${parseNodeLockVersion(
          lockDriftedSecond,
        )}`,
      );
      const lockSynced = transformNodeLockJson(lockDriftedSecond, "0.9.0");
      assert(
        parseNodeLockVersion(lockSynced) === "0.9.0",
        `package-lock.json after transform should be 0.9.0, got ${parseNodeLockVersion(
          lockSynced,
        )}`,
      );

      const pyprojectDriftedSecondBound =
        '[project]\nname = "vantadb-crewai"\nversion = "0.9.0"\ndependencies = [\n  "vantadb-py>=0.6.1,<0.10.0",\n]\n[project.optional-dependencies]\ndev = [\n  "vantadb-py>=0.6.1,<0.9.0",\n]\n';
      assert(
        parsePyprojectVersionAndBound(pyprojectDriftedSecondBound) !== "0.9.0 (<0.10.0)",
        `pyproject.toml second occurrence drift missed: got ${parsePyprojectVersionAndBound(
          pyprojectDriftedSecondBound,
        )}`,
      );
      const pyprojectSynced = transformPyprojectToml(pyprojectDriftedSecondBound, "0.9.0");
      assert(
        parsePyprojectVersionAndBound(pyprojectSynced) === "0.9.0 (<0.10.0)",
        `pyproject.toml after transform should match, got ${parsePyprojectVersionAndBound(
          pyprojectSynced,
        )}`,
      );

      const mcpDriftedSecond =
        "# Header\nCurrent MCP implementation version: 0.9.0\nFooter: Current MCP implementation version: 0.8.0\n";
      assert(
        parseMcpVersion(mcpDriftedSecond) !== "0.9.0",
        `MCP.md second occurrence drift missed: got ${parseMcpVersion(mcpDriftedSecond)}`,
      );
      assert(
        parseMcpVersion(transformMcpMd(mcpDriftedSecond, "0.9.0")) === "0.9.0",
        "MCP.md transform should synchronize all occurrences",
      );

      const openApiDriftedSecond =
        'openapi: "3.1.0"\ninfo:\n  title: VantaDB\n  version: "0.9.0"\n  version: "0.8.0"\n';
      assert(
        parseOpenApiVersion(openApiDriftedSecond) !== "0.9.0",
        `openapi.yaml second occurrence drift missed: got ${parseOpenApiVersion(
          openApiDriftedSecond,
        )}`,
      );
      assert(
        parseOpenApiVersion(transformOpenApiYaml(openApiDriftedSecond, "0.9.0")) === "0.9.0",
        "openapi.yaml transform should synchronize all occurrences",
      );

      const surfaceDriftedSecond =
        "> **workspace version: 0.9.0**\n> **workspace version: 0.8.0**\n";
      assert(
        parseSurfaceManifestVersion(surfaceDriftedSecond) !== "0.9.0",
        `SURFACE_MANIFEST.md second occurrence drift missed: got ${parseSurfaceManifestVersion(
          surfaceDriftedSecond,
        )}`,
      );

      const releaseDriftedSecond =
        '{\n  "version": "0.9.0",\n  "tag": "v0.9.0",\n  "tag": "v0.8.0"\n}\n';
      assert(
        parseReleaseManifestVersionAndTag(releaseDriftedSecond) !== "0.9.0 (v0.9.0)",
        `release-manifest.json second occurrence drift missed: got ${parseReleaseManifestVersionAndTag(
          releaseDriftedSecond,
        )}`,
      );

      const nodeCargoDriftedSecond =
        '[package]\nname = "vantadb-node"\nversion = "0.9.0"\n[dependencies]\nvanta-memory = { path = "../vanta-memory", version = "0.9.0" }\n[dev-dependencies]\nvanta-memory = { path = "../vanta-memory", version = "0.8.0" }\n';
      assert(
        parseNodeCargoVersion(nodeCargoDriftedSecond) !== "0.9.0",
        `vantadb/native/Cargo.toml second occurrence drift missed: got ${parseNodeCargoVersion(
          nodeCargoDriftedSecond,
        )}`,
      );
      assert(
        parseNodeCargoVersion(transformNodeCargoToml(nodeCargoDriftedSecond, "0.9.0")) === "0.9.0",
        "vantadb/native/Cargo.toml transform should synchronize all occurrences",
      );

      const wsDepsDriftedSecond =
        '[workspace.dependencies]\nvantadb = { path = ".", version = "0.9.0" }\nvanta-memory = { path = "vanta-memory", version = "0.9.0" }\nvantadb = { path = ".", version = "0.8.0" }\n';
      assert(
        parseWorkspaceInternalDeps(wsDepsDriftedSecond) !== "0.9.0",
        `Cargo.toml [workspace.dependencies] second occurrence drift missed: got ${parseWorkspaceInternalDeps(
          wsDepsDriftedSecond,
        )}`,
      );
      assert(
        parseWorkspaceInternalDeps(transformWorkspaceInternalDeps(wsDepsDriftedSecond, "0.9.0")) ===
          "0.9.0",
        "Cargo.toml [workspace.dependencies] transform should synchronize all occurrences",
      );

      const cargoWithThirdPartyTable =
        '[package]\nname = "vantadb-openai"\nversion = "0.9.0"\n\n[dependencies.pyo3]\nversion = "0.30"\n';
      assert(
        parseCargoPkgVersion(cargoWithThirdPartyTable) === "0.9.0",
        `third-party dependency table caused false positive: got ${parseCargoPkgVersion(
          cargoWithThirdPartyTable,
        )}`,
      );
    },
  );

  // 12. FIND-639: fail closed on regeneration errors (gen-surface / gen-index)
  check(
    "gen-surface failure: fails closed when gen-surface-manifest.mjs or gen-index.mjs fails",
    () => {
      const errors = [];
      const surfaceFailCount = runRegenerationSteps({
        existsFn: () => true,
        resolveFn: (rel) => rel,
        log: () => {},
        errorLog: (msg) => errors.push(msg),
        execFn: (scriptPath) => {
          if (scriptPath.includes("gen-surface-manifest.mjs")) {
            throw new Error("simulated gen-surface crash");
          }
        },
      });
      assert(
        surfaceFailCount === 1,
        `expected 1 failure on gen-surface crash, got ${surfaceFailCount}`,
      );
      assert(
        errors.some(
          (e) =>
            e.includes("gen-surface-manifest.mjs") && e.includes("simulated gen-surface crash"),
        ),
        `expected error log for gen-surface-manifest.mjs, got ${JSON.stringify(errors)}`,
      );

      const indexErrors = [];
      const indexFailCount = runRegenerationSteps({
        existsFn: () => true,
        resolveFn: (rel) => rel,
        log: () => {},
        errorLog: (msg) => indexErrors.push(msg),
        execFn: (scriptPath) => {
          if (scriptPath.includes("gen-index.mjs")) {
            throw new Error("simulated gen-index crash");
          }
        },
      });
      assert(indexFailCount === 1, `expected 1 failure on gen-index crash, got ${indexFailCount}`);
      assert(
        indexErrors.some(
          (e) => e.includes("gen-index.mjs") && e.includes("simulated gen-index crash"),
        ),
        `expected error log for gen-index.mjs, got ${JSON.stringify(indexErrors)}`,
      );

      const missingErrors = [];
      const missingFailCount = runRegenerationSteps({
        existsFn: () => false,
        resolveFn: (rel) => rel,
        log: () => {},
        errorLog: (msg) => missingErrors.push(msg),
        execFn: () => {},
      });
      assert(
        missingFailCount === 2,
        `expected 2 failures when scripts missing, got ${missingFailCount}`,
      );
    },
  );

  // FIND-959: standalone lock own-version parse/transform + spec coverage.
  check("lock: parse reads the OWN package version out of a Cargo.lock", () => {
    const lock = [
      "# This file is automatically @generated by Cargo.",
      "version = 4",
      "",
      "[[package]]",
      'name = "ahash"',
      'version = "0.8.12"',
      'source = "registry+https://github.com/rust-lang/crates.io-index"',
      "",
      "[[package]]",
      'name = "vantadb-openai"',
      'version = "0.9.0"',
      "dependencies = [",
      ' "ahash",',
      "]",
      "",
    ].join("\n");
    assert(
      parseLockOwnVersion(lock, "vantadb-openai") === "0.9.0",
      `got ${parseLockOwnVersion(lock, "vantadb-openai")}`,
    );
    const out = transformLockVersion(lock, "vantadb-openai", "0.10.0");
    assert(parseLockOwnVersion(out, "vantadb-openai") === "0.10.0", "transform did not bump");
    assert(parseLockOwnVersion(out, "ahash") === "0.8.12", "a foreign package changed");
    assert(parseLockOwnVersion(lock, "missing-crate") === null, "absent crate must be null");
  });
  check("lock: buildTargetSpecs covers the 4 standalone locks (not fuzz/threads-kernel)", () => {
    const names = buildTargetSpecs("0.10.0").map((s) => s.relPath);
    for (const p of [
      "providers/openai/Cargo.lock",
      "providers/ollama/Cargo.lock",
      "providers/litellm/Cargo.lock",
      "vantadb/native/Cargo.lock",
    ]) {
      assert(names.includes(p), `missing lock spec ${p}`);
    }
    assert(!names.includes("fuzz/Cargo.lock"), "fuzz lock must stay out (own 0.0.0 version)");
    assert(
      !names.includes("vantadb/wasm/threads-kernel/Cargo.lock"),
      "threads-kernel lock must stay out (own 0.1.0 version)",
    );
  });

  const failed = results.filter((r) => !r.ok);
  for (const r of results) {
    console.log(`${r.ok ? "ok  " : "FAIL"}  ${r.name}${r.ok ? "" : ` -- ${r.error}`}`);
  }
  console.log(
    `\n${results.length - failed.length}/${results.length} assertions passed${
      failed.length ? ` — ${failed.length} FAILED` : ""
    }`,
  );
  return failed.length === 0;
}

// --------------------------------------------------------------------- main

const ARGS = process.argv.slice(2);

if (ARGS.includes("--help")) {
  console.log(
    [
      "sync-workspace-version.mjs — synchronize monorepo manifests to Cargo.toml workspace version",
      "",
      "  --check       (default) verify all tracked manifests match workspace version; exit 1 on drift",
      "  --write       write synchronized versions to disk and regenerate surface manifest",
      "  --self-test   run in-memory transformation assertions and exit 0",
      "  --help        display this help text",
      "",
      "exit codes: 0 ok · 1 drift detected / assertions failed · 2 evaluation error",
    ].join("\n"),
  );
  process.exit(0);
}

if (ARGS.includes("--self-test")) {
  process.exit(selfTest() ? 0 : 1);
}

const writeMode = ARGS.includes("--write");

let cargoToml;
try {
  cargoToml = readFileSync(abs("Cargo.toml"), "utf8");
} catch (e) {
  console.error(`ERROR: unable to read Cargo.toml from ${ROOT}: ${e.message}`);
  process.exit(2);
}

const workspaceVersion = parseWorkspaceVersion(cargoToml);
if (!workspaceVersion) {
  console.error("ERROR: failed to extract [workspace.package] version from root Cargo.toml");
  process.exit(2);
}

console.log(`Workspace version: ${workspaceVersion} (from Cargo.toml)`);
console.log(`Mode: ${writeMode ? "WRITE (sync to disk)" : "CHECK (read-only audit)"}\n`);

const specs = buildTargetSpecs(workspaceVersion);
let driftedCount = 0;
let updatedCount = 0;
let failedCount = 0;

for (const spec of specs) {
  const fullPath = abs(spec.relPath);
  let content;
  try {
    content = readFileSync(fullPath, "utf8");
  } catch (e) {
    console.error(`FAIL: ${spec.name}: unable to read file (${e.message})`);
    driftedCount++;
    // In write mode an unreadable target can never be synced: count it as a
    // failure so --write stays fail-closed (FIND-468).
    if (writeMode) failedCount++;
    continue;
  }

  const found = spec.parse(content);
  const match = found === spec.expected;

  if (match) {
    console.log(`ok   ${spec.name}: ${found}`);
  } else {
    driftedCount++;
    console.log(
      `DRIFT ${spec.name}: found '${found ?? "(unreadable)"}', expected '${spec.expected}'`,
    );

    if (writeMode) {
      const transformed = spec.transform(content, workspaceVersion);
      // Fail-closed (FIND-468): a transform whose regex missed returns the
      // input unchanged and used to count as success. Re-parse the result;
      // if it still does not satisfy the expectation, do not write and count
      // it as a failure so --write cannot exit 0 on a half-synced release.
      if (spec.parse(transformed) !== spec.expected) {
        failedCount++;
        console.error(
          `  -> FAIL ${spec.name}: transform did not produce '${spec.expected}' (regex miss?); file left untouched`,
        );
        continue;
      }
      try {
        writeFileSync(fullPath, transformed, "utf8");
        console.log(`  -> updated ${spec.name} on disk`);
        updatedCount++;
      } catch (e) {
        failedCount++;
        console.error(`  -> ERROR writing ${spec.name}: ${e.message}`);
      }
    }
  }
}

if (writeMode) {
  // Regenerate SURFACE_MANIFEST.md, docs/index.md and llms.txt; fail closed on any error (FIND-639)
  failedCount += runRegenerationSteps();

  console.log(`\nSync complete: ${updatedCount} file(s) updated.`);
  if (failedCount > 0) {
    console.error(
      `FAILED: ${failedCount} target(s) could not be synchronized to ${workspaceVersion}.`,
    );
    process.exit(1);
  }
  if (driftedCount > 0) {
    console.error(`Note: ${driftedCount} target(s) were drifted; all rewrites verified.`);
  }
  process.exit(0);
}

if (driftedCount > 0) {
  console.error(
    `\nFAILED: ${driftedCount} target(s) drifted from workspace version ${workspaceVersion}.`,
  );
  console.error(
    "Run `node scripts/docs/sync-workspace-version.mjs --write` to synchronize all manifests.",
  );
  process.exit(1);
}

console.log(
  `\nOK: All ${specs.length} manifests synchronized with workspace version ${workspaceVersion}.`,
);
process.exit(0);
