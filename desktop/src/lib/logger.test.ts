// Logger console-fallback path (vitest, jsdom): outside Tauri (no
// `__TAURI_INTERNALS__`) every helper must call the matching `console.*`
// synchronously and never touch the plugin.
import { describe, expect, it, vi } from "vitest";
import { logDebug, logError, logInfo, logWarn } from "./logger";

describe("logger console fallback", () => {
  it("routes each level to the matching console method outside Tauri", () => {
    expect("__TAURI_INTERNALS__" in window).toBe(false);
    const debug = vi.spyOn(console, "debug").mockImplementation(() => {});
    const info = vi.spyOn(console, "info").mockImplementation(() => {});
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    try {
      logDebug("d");
      logInfo("i");
      logWarn("w");
      logError("e");
      expect(debug).toHaveBeenCalledWith("d");
      expect(info).toHaveBeenCalledWith("i");
      expect(warn).toHaveBeenCalledWith("w");
      expect(error).toHaveBeenCalledWith("e");
    } finally {
      debug.mockRestore();
      info.mockRestore();
      warn.mockRestore();
      error.mockRestore();
    }
  });
});
