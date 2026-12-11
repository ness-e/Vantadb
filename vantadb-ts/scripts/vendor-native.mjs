#!/usr/bin/env node
// vendor-native.mjs (JS-01C)
//
// Copies the napi loader (index.js / index.cjs / index.d.ts) and every built
// `.node` binary from `vantadb-node/` into `vantadb-ts/vendor/native/`, then
// re-applies the `VantaDB` export alias that `napi build` drops
// (`vantadb-node/scripts/patch-exports.mjs`, run with the vendor dir as cwd).
//
// `vendor/` is build output (gitignored): it is generated before `npm pack`,
// never committed. The release matrix uploads one `.node` per target; this
// script copies whatever is present, so a typecheck-only run (no binaries)
// still gets the loader and .d.ts.
//
// Usage: node vantadb-ts/scripts/vendor-native.mjs
import { copyFileSync, existsSync, mkdirSync, readdirSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const tsRoot = resolve(here, "..");
const source = resolve(tsRoot, "..", "vantadb-node");
const dest = join(tsRoot, "vendor", "native");

if (!existsSync(source)) {
  console.error(`vendor-native: source not found: ${source}`);
  process.exit(1);
}
mkdirSync(dest, { recursive: true });

const copied = [];
for (const name of ["index.js", "index.cjs", "index.d.ts"]) {
  const from = join(source, name);
  if (!existsSync(from)) {
    console.error(`vendor-native: missing ${from}`);
    process.exit(1);
  }
  copyFileSync(from, join(dest, name));
  copied.push(name);
}
for (const name of readdirSync(source)) {
  if (name.endsWith(".node")) {
    copyFileSync(join(source, name), join(dest, name));
    copied.push(name);
  }
}

execFileSync(process.execPath, [join(source, "scripts", "patch-exports.mjs")], {
  cwd: dest,
  stdio: "inherit",
});

console.log(`vendor-native: ${copied.length} file(s) -> ${dest}`);
