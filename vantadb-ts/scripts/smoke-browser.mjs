#!/usr/bin/env node
// smoke-browser.mjs (JS-01I)
//
// Browser-bundle smoke of the packed tarball, complementing smoke-pack.mjs
// (which covers the Node/native path):
//
// 1. `npm pack` the unified package and extract it into a temp app's
//    node_modules (no install: no dependencies to resolve).
// 2. Build a Vite browser bundle importing `vantadb` with vite-plugin-wasm
//    (the wasm-bindgen glue imports the .wasm as a module).
// 3. Assert: the build succeeds, a .wasm asset is emitted, and no native
//    artifact (`vantadb_native`, `.node`) enters the output.
// 4. Assert the negative: `vantadb/native` is blocked for the browser
//    (`"browser": null` in its exports), so a browser build fails instead of
//    silently bundling the .node.
//
// Usage: node scripts/smoke-browser.mjs   (from vantadb-ts/)
import { execSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { build } from "vite";
import wasm from "vite-plugin-wasm";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const tmp = mkdtempSync(join(tmpdir(), "vantadb-browser-smoke-"));
let failed = false;

function extractTarball(app) {
  const out = execSync(`npm pack --pack-destination "${tmp}"`, {
    cwd: root,
    encoding: "utf8",
    stdio: ["ignore", "pipe", "inherit"],
  });
  const tgz = out.trim().split(/\r?\n/).pop();
  const dest = join(app, "node_modules", "vantadb");
  mkdirSync(dest, { recursive: true });
  execSync(`tar -xzf "${join(tmp, tgz)}" -C "${dest}" --strip-components=1`);
}

function bundle(app, entry, outDir) {
  return build({
    root: app,
    configFile: false,
    logLevel: "silent",
    plugins: [wasm()],
    build: {
      outDir,
      emptyOutDir: true,
      minify: false,
      rollupOptions: { input: join(app, entry) },
    },
  });
}

function listFiles(dir) {
  const files = [];
  const walk = (current) => {
    for (const entry of readdirSync(current, { withFileTypes: true })) {
      const full = join(current, entry.name);
      if (entry.isDirectory()) walk(full);
      else files.push(full);
    }
  };
  walk(dir);
  return files;
}

function jsOf(dir) {
  return listFiles(dir)
    .filter((f) => f.endsWith(".js"))
    .map((f) => readFileSync(f, "utf8"));
}

try {
  const app = join(tmp, "app");
  extractTarball(app);

  writeFileSync(
    join(app, "wasm-entry.mjs"),
    [
      'import { Client } from "vantadb";',
      'const db = await Client.open({ backend: "wasm" });',
      'await db.put({ namespace: "browser", key: "k", payload: "hello" });',
      "await db.close();",
      'console.log("BROWSER SMOKE OK");',
      "",
    ].join("\n"),
  );

  await bundle(app, "wasm-entry.mjs", "dist");
  const outDir = join(app, "dist");
  const files = listFiles(outDir);
  const js = jsOf(outDir);
  const wasmAssets = files
    .filter((f) => f.endsWith(".wasm"))
    .map((f) => f.slice(outDir.length + 1));
  if (wasmAssets.length === 0)
    throw new Error(`no .wasm asset emitted (files: ${files.join(", ")})`);
  const bundled = js.join("\n");
  // The native loader requires `vantadb_native.<platform>.node`; that literal
  // must not reach a browser bundle (the word "node" alone appears in docs).
  const leak = /vantadb_native/.exec(bundled);
  if (leak) {
    const at = leak.index;
    throw new Error(
      `native artifact leaked into the browser bundle ("${leak[0]}"): …${bundled.slice(
        Math.max(0, at - 120),
        at + 120,
      )}…`,
    );
  }
  if (files.some((f) => f.endsWith(".node")))
    throw new Error("a .node binary was emitted into the browser bundle");
  console.log(`[browser-smoke] wasm bundle ok (${wasmAssets.join(", ")})`);

  // Negative: the native entrypoint resolves to the browser stub, never the
  // loader (the .node must not enter a browser bundle).
  writeFileSync(join(app, "native-entry.mjs"), 'import "vantadb/native";\n');
  await bundle(app, "native-entry.mjs", "dist-native");
  const nativeOut = jsOf(join(app, "dist-native")).join("\n");
  if (nativeOut.includes("vantadb_native")) {
    throw new Error("the native loader entered the vantadb/native browser bundle");
  }
  if (!nativeOut.includes("Node-only")) {
    throw new Error("vantadb/native did not resolve to the browser stub");
  }
  console.log("[browser-smoke] vantadb/native -> browser stub (no native loader)");
  console.log("[browser-smoke] PASSED");
} catch (e) {
  failed = true;
  console.error(`[browser-smoke] FAILED: ${e.message}`);
} finally {
  rmSync(tmp, { recursive: true, force: true });
}
process.exitCode = failed ? 1 : 0;
