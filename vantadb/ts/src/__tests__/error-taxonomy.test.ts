import { describe, it, expect } from "vitest";
import { execFileSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { DbError, DEFAULT_RECOVERY_HINTS, ERROR_CODES, fromNativeError } from "../errors.js";

const here = dirname(fileURLToPath(import.meta.url));
const vendorScript = join(here, "..", "..", "scripts", "vendor-native.mjs");

describe("FFI error taxonomy {code, message, hint} (FIND-1160, ERROR_HANDLING.md §3/§4.1)", () => {
  it("provides a non-empty recovery hint for every canonical ERROR_CODES value", () => {
    for (const code of Object.values(ERROR_CODES)) {
      const hint = DEFAULT_RECOVERY_HINTS[code];
      expect(typeof hint).toBe("string");
      expect(hint.length).toBeGreaterThan(0);

      const err = new DbError(code, "boom");
      expect(err.code).toBe(code);
      expect(err.message).toBe("boom");
      expect(err.hint).toBe(hint);

      const json = err.toJSON();
      expect(json.code).toBe(code);
      expect(json.message).toBe("boom");
      expect(json.hint).toBe(hint);
    }
  });

  it("omits hint when code is unknown and no explicit hint is provided", () => {
    const err = new DbError("CUSTOM_TEST", "msg");
    expect(err.hint).toBeUndefined();
    expect("hint" in err.toJSON()).toBe(false);
  });

  it("prefers explicit details.hint over the default recovery hint", () => {
    const err = new DbError(ERROR_CODES.BUSY, "locked", { hint: "Retry after 50ms" });
    expect(err.hint).toBe("Retry after 50ms");
    expect(err.toJSON().hint).toBe("Retry after 50ms");
  });

  it("propagates a structured .hint property in fromNativeError while preserving cause", () => {
    const raw = Object.assign(new Error("VANTADB_TIMEOUT: timed out"), {
      hint: "Increase request timeout to 10s",
    });
    const wrapped = fromNativeError(raw, "search");
    expect(wrapped.code).toBe(ERROR_CODES.TIMEOUT);
    expect(wrapped.hint).toBe("Increase request timeout to 10s");
    expect(wrapped.toJSON().hint).toBe("Increase request timeout to 10s");
    expect(wrapped.cause).toBe(raw);
  });
});

describe("vendor-native.mjs --check (FIND-1160)", () => {
  it("reports in-sync version when vendor/native matches vantadb/native", () => {
    const out = execFileSync(process.execPath, [vendorScript, "--check"], {
      encoding: "utf8",
    });
    expect(out).toContain("--check OK");
  });
});
