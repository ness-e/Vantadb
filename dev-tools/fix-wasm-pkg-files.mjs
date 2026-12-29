#!/usr/bin/env node
// fix-wasm-pkg-files.mjs
//
// Ensure the wasm-pack generated `vendor/wasm/package.json` ships every runtime file
// the glue code imports. wasm-pack's default `files` array omits `snippets/`
// (generated for `#[wasm_bindgen(inline_js = ...)]`), so the published tarball
// misses `snippets/<hash>/inline0.js` while `vantadb_wasm.js` imports it —
// any `import "vantadb-wasm"` then dies with ERR_MODULE_NOT_FOUND
// (caught by TS-07 smoke-pack, 2026-09-22, vantadb-wasm@0.6.0 broken).
//
// Build wiring: invoked by `.github/workflows/release-npm-61.yml` in the
// publish-wasm job, right after `wasm-pack build --release` (+ d.ts override).
//
// Usage:
//   node dev-tools/fix-wasm-pkg-files.mjs          # patch vendor/wasm/package.json in place
//
// Exit codes: 0 patched or already ok; 1 vendor/wasm/package.json not found.

import { existsSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join, resolve } from "node:path";

const __dirname = dirname(fileURLToPath(import.meta.url));
const repoRoot = resolve(__dirname, "..");

const MANIFEST = join(repoRoot, "vantadb", "ts", "vendor", "wasm", "package.json");
const SNIPPETS_DIR = join(repoRoot, "vantadb", "ts", "vendor", "wasm", "snippets");

if (!existsSync(MANIFEST)) {
  console.error(`fix-wasm-pkg-files: manifest not found: ${MANIFEST}`);
  process.exit(1);
}

const manifest = JSON.parse(readFileSync(MANIFEST, "utf8"));
if (!Array.isArray(manifest.files)) {
  manifest.files = [];
}

let changed = false;
if (existsSync(SNIPPETS_DIR) && !manifest.files.some((f) => f.startsWith("snippets"))) {
  manifest.files.push("snippets/");
  changed = true;
}

if (changed) {
  writeFileSync(MANIFEST, JSON.stringify(manifest, null, 2) + "\n", "utf8");
  console.log("fix-wasm-pkg-files: added snippets/ to vendor/wasm/package.json files");
} else {
  console.log("fix-wasm-pkg-files: vendor/wasm/package.json already ok (no change)");
}

// wasm-pack writes a `*` .gitignore inside pkg/. When copied into vendor/wasm/
// npm pack honors it and silently drops the whole WASM directory even though
// `files` includes vendor/wasm/ (publint: exports ./wasm file not published).
const NESTED_GITIGNORE = join(repoRoot, "vantadb", "ts", "vendor", "wasm", ".gitignore");
if (existsSync(NESTED_GITIGNORE)) {
  rmSync(NESTED_GITIGNORE);
  console.log("fix-wasm-pkg-files: removed vendor/wasm/.gitignore");
}
