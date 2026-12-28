// Tauri-path tests for crash.ts: inside Tauri the drain invokes
// `vanta_crash_take` (the no-mocks empty-list path is covered in crash.test.ts).
import { afterEach, describe, expect, it } from "vitest";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { crashTake } from "./crash";

afterEach(() => {
  clearMocks();
});

describe("crashTake Tauri path (mockIPC)", () => {
  it("returns the reports drained by vanta_crash_take", async () => {
    const reports = [
      { name: "crash-2026-01-01.log", content: "panic: boom" },
      { name: "crash-2026-01-02.log", content: "panic: bang" },
    ];
    mockIPC((cmd) => {
      if (cmd === "vanta_crash_take") return reports;
    });
    await expect(crashTake()).resolves.toEqual(reports);
  });

  it("returns [] when the backend has no pending reports", async () => {
    mockIPC((cmd) => {
      if (cmd === "vanta_crash_take") return [];
    });
    await expect(crashTake()).resolves.toEqual([]);
  });
});
