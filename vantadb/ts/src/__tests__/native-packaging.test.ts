import { describe, it, expect } from "vitest";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

/**
 * EGO-17 (JS-01, ADR-0068): the native runtime is VENDORED inside the package.
 * `scripts/vendor-native.mjs` copies the napi loader + `.node` binaries from
 * `vantadb/native/` into `vendor/native/`, so:
 *   - `vendor/native/` and `vendor/wasm/` MUST ship in `files` (else the
 *     published tarball has no backend), and
 *   - `vantadb-node` MUST NOT be a runtime dependency: a `dependencies` entry
 *     reintroduces the second npm package the unification removed, and the
 *     vendored copy is the one the loader resolves.
 */
const pkg = JSON.parse(
  readFileSync(join(dirname(fileURLToPath(import.meta.url)), "..", "..", "package.json"), "utf8"),
) as {
  dependencies?: Record<string, string>;
  devDependencies?: Record<string, string>;
  files?: string[];
};

describe("native packaging (EGO-17, JS-01)", () => {
  it("ships the vendored runtimes in files", () => {
    expect.hasAssertions();
    expect(pkg.files).toContain("vendor/native/");
    expect(pkg.files).toContain("vendor/wasm/");
  });

  it("has no runtime dependency on the native package", () => {
    expect(pkg.dependencies?.["vantadb-node"]).toBeUndefined();
    expect(Object.keys(pkg.dependencies ?? {})).toEqual([]);
  });
});
