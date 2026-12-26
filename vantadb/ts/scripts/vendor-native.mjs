#!/usr/bin/env node
// vendor-native.mjs (JS-01C)
//
// Copies the napi loader (index.js / index.cjs / index.d.ts) and every built
// `.node` binary from `vantadb/native/` into `vantadb/ts/vendor/native/`, then
// re-applies the `VantaDB` export alias that `napi build` drops
// (`vantadb/native/scripts/patch-exports.mjs`, run with the vendor dir as cwd).
//
// `vendor/` is build output (gitignored): it is generated before `npm pack`,
// never committed. The release matrix uploads one `.node` per target; this
// script copies whatever is present, so a typecheck-only run (no binaries)
// still gets the loader and .d.ts.
//
// Usage:
//   node vantadb/ts/scripts/vendor-native.mjs          # copy + verify version
//   node vantadb/ts/scripts/vendor-native.mjs --check  # fail on version or file drift
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const checkMode = process.argv.includes("--check");
const here = dirname(fileURLToPath(import.meta.url));
const tsRoot = resolve(here, "..");
const source = resolve(tsRoot, "..", "native");
const dest = join(tsRoot, "vendor", "native");

function readVersion(dir) {
  const pkgPath = join(dir, "package.json");
  if (!existsSync(pkgPath)) {
    console.error(`vendor-native: missing package.json: ${pkgPath}`);
    process.exit(1);
  }
  const pkg = JSON.parse(readFileSync(pkgPath, "utf8"));
  if (typeof pkg.version !== "string" || pkg.version.length === 0) {
    console.error(`vendor-native: invalid version in ${pkgPath}`);
    process.exit(1);
  }
  return pkg.version;
}

function sha256(filePath) {
  return createHash("sha256").update(readFileSync(filePath)).digest("hex");
}

if (!existsSync(source)) {
  console.error(`vendor-native: source not found: ${source}`);
  process.exit(1);
}

const nativeVersion = readVersion(source);
const tsVersion = readVersion(tsRoot);
if (nativeVersion !== tsVersion) {
  console.error(
    `vendor-native: version mismatch — vantadb/native is ${nativeVersion}, vantadb/ts is ${tsVersion}`,
  );
  process.exit(1);
}

const trackedFiles = ["index.js", "index.cjs", "index.d.ts"];
for (const name of trackedFiles) {
  const from = join(source, name);
  if (!existsSync(from)) {
    console.error(`vendor-native: missing ${from}`);
    process.exit(1);
  }
}

if (checkMode) {
  const drift = [];
  for (const name of trackedFiles) {
    const from = join(source, name);
    const to = join(dest, name);
    if (!existsSync(to)) {
      drift.push(`${name} (missing in vendor/native)`);
      continue;
    }
    if (sha256(from) !== sha256(to)) {
      const fromLines = readFileSync(from, "utf8").split(/\r?\n/).length;
      const toLines = readFileSync(to, "utf8").split(/\r?\n/).length;
      drift.push(`${name} (drift: source ${fromLines}L vs vendor ${toLines}L)`);
    }
  }
  if (drift.length > 0) {
    console.error(
      `vendor-native: --check FAIL (version ${nativeVersion}, ${drift.join(
        ", ",
      )}) — run \`npm run vendor:native\``,
    );
    process.exit(3);
  }
  console.log(`vendor-native: --check OK (version ${nativeVersion}, in sync)`);
  process.exit(0);
}

mkdirSync(dest, { recursive: true });

const copied = [];
for (const name of trackedFiles) {
  copyFileSync(join(source, name), join(dest, name));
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

console.log(`vendor-native: ${copied.length} file(s) -> ${dest} (version ${nativeVersion})`);
