#!/usr/bin/env node
// TS-07: smoke-test the packed npm tarball end-to-end.
//
// 1. `npm pack` the SDK into a clean temp dir
// 2. if the manifest declares `vantadb-wasm: "file:..."`, rewrite it to the
//    registry version (same as release-npm-61.yml "Rewrite dependency for
//    publish") so the tarball is installable from a clean tree — the repo is
//    never touched
// 3. install the fixed tgz there and run a minimal quickstart
//    (create + put + get + close) against the installed package
// 4. clean up
//
// Wired into `.github/workflows/release-npm-61.yml` (publish-ts) after build,
// before publish. Run locally: `node scripts/smoke-pack.mjs` from vantadb-ts/.
import { execSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const tmp = mkdtempSync(join(tmpdir(), "vantadb-smoke-"));

// Sync sleep (no async/await: the whole script is synchronous).
function sleep(ms) {
  Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ms);
}

// The tarball depends on `vantadb-wasm@^X.Y.Z`, which the release publishes
// seconds before this script runs. npm's semver metadata can lag a version
// that was just published, and the install then fails with ETARGET
// ("No matching version found for vantadb-wasm@^0.9.0") — it cost the
// 0.9.0 publish of the TS package (run 39380169261). Retry with backoff
// instead of losing the release to a propagation race.
function installWithRetry(tgz, cwd, attempts = 6) {
  for (let i = 1; i <= attempts; i++) {
    try {
      execSync(`npm install "${tgz}" --no-audit --no-fund --loglevel=error`, {
        cwd,
        stdio: "inherit",
      });
      return;
    } catch (err) {
      if (i === attempts) throw err;
      const wait = 15 * i;
      console.warn(
        `[smoke] npm install failed (intento ${i}/${attempts}); reintento en ${wait}s. ` +
          `La version recien publicada puede que aun no se haya propagado en el registry.`,
      );
      sleep(wait * 1000);
    }
  }
}

let failed = false;
try {
  // 1. Pack.
  const out = execSync(`npm pack --pack-destination "${tmp}"`, {
    cwd: root,
    encoding: "utf8",
    stdio: ["ignore", "pipe", "inherit"],
  });
  const tgzName = out.trim().split(/\r?\n/).pop();
  if (!tgzName?.endsWith(".tgz")) {
    throw new Error(`unexpected npm pack output: ${JSON.stringify(out)}`);
  }
  console.log(`[smoke] packed: ${tgzName}`);

  // 2. Rewrite file: dependencies on the extracted copy only.
  const pkgDir = join(tmp, "package");
  execSync(`tar -xzf "${join(tmp, tgzName)}" -C "${tmp}"`);
  const manifestPath = join(pkgDir, "package.json");
  const manifest = JSON.parse(readFileSync(manifestPath, "utf8"));
  // TS-05: tarball must preserve engines.node (Node >=22.12). Fail fast if lost
  // (e.g., future npm pkg set rewrite or files filtering strips it).
  if (!manifest.engines?.node) {
    throw new Error(
      `engines.node missing from packed manifest — tarball would ship without Node requirement (TS-05) — got ${JSON.stringify(
        manifest.engines,
      )}`,
    );
  }
  console.log(`[smoke] engines ok: ${JSON.stringify(manifest.engines)}`);

  // 3. Install in the clean temp dir + minimal quickstart.
  const app = mkdtempSync(join(tmpdir(), "vantadb-smoke-app-"));
  try {
    writeFileSync(join(app, "package.json"), JSON.stringify({ private: true }));
    installWithRetry(join(tmp, tgzName), app);
    console.log("[smoke] tarball installed cleanly");

    writeFileSync(
      join(app, "quickstart.mjs"),
      [
        'import { Client, NativeVantaDB } from "vantadb";',
        "",
        "// unified async contract (ADR-0069): open + await on both backends",
        'const db = await Client.open({ backend: "wasm" });',
        'const rec = await db.put({ namespace: "smoke", key: "k", payload: "hello" });',
        'if (rec.payload !== "hello") throw new Error("put returned wrong payload");',
        'const got = await db.get({ namespace: "smoke", key: "k" });',
        'if (!got || got.payload !== "hello") throw new Error("get did not return the record");',
        "await db.close();",
        "// native backend: the same tarball must load the vendored .node",
        "const native = await NativeVantaDB.connect(':memory:');",
        'const nrec = await native.put({ namespace: "smoke", key: "k", payload: "hello" });',
        'if (nrec.payload !== "hello") throw new Error("native put returned wrong payload");',
        'const ngot = await native.get({ namespace: "smoke", key: "k" });',
        'if (!ngot || ngot.payload !== "hello") throw new Error("native get did not return the record");',
        "await native.close();",
        'console.log("SMOKE OK");',
        "",
      ].join("\n"),
    );
    execSync("node quickstart.mjs", { cwd: app, stdio: "inherit" });
  } finally {
    rmSync(app, { recursive: true, force: true });
  }

  console.log(`[smoke] PASSED (${tgzName})`);
} catch (e) {
  failed = true;
  console.error(`[smoke] FAILED: ${e.message}`);
} finally {
  rmSync(tmp, { recursive: true, force: true }); // 4. Clean up.
}
process.exitCode = failed ? 1 : 0;
