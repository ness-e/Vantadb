// Tauri-path tests for updater.ts: the wrappers dynamically import the
// updater/process plugins, which invoke (read from the installed sources):
//   check -> `plugin:updater|check`
//   update.downloadAndInstall -> `plugin:updater|download_and_install`
//   update.close -> Resource.close -> `plugin:resources|close`
//   relaunch -> `plugin:process|restart`
import { afterEach, describe, expect, it } from "vitest";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { checkForUpdates, installAndRestart } from "./updater";

afterEach(() => {
  clearMocks();
});

const META = {
  rid: 1,
  currentVersion: "1.0.0",
  version: "2.0.0",
  date: "2026-01-01",
  body: "fixes and features",
  rawJson: {},
};

describe("updater Tauri path (mockIPC)", () => {
  it("checkForUpdates returns {version, notes} when an update exists", async () => {
    mockIPC((cmd) => {
      if (cmd === "plugin:updater|check") return META;
      if (cmd === "plugin:resources|close") return null;
    });
    await expect(checkForUpdates()).resolves.toEqual({
      version: "2.0.0",
      notes: "fixes and features",
    });
  });

  it("checkForUpdates returns null when no update is available", async () => {
    mockIPC((cmd) => {
      if (cmd === "plugin:updater|check") return null;
    });
    await expect(checkForUpdates()).resolves.toBeNull();
  });

  it("installAndRestart invokes download_and_install then process restart", async () => {
    const seen: string[] = [];
    mockIPC((cmd) => {
      seen.push(cmd);
      if (cmd === "plugin:updater|check") return META;
      if (cmd === "plugin:updater|download_and_install") return null;
      if (cmd === "plugin:process|restart") return null;
      if (cmd === "plugin:resources|close") return null;
    });
    await installAndRestart();
    expect(seen).toContain("plugin:updater|download_and_install");
    expect(seen).toContain("plugin:process|restart");
    expect(seen.indexOf("plugin:updater|download_and_install")).toBeLessThan(
      seen.indexOf("plugin:process|restart"),
    );
  });

  it("installAndRestart is a no-op when no update is available", async () => {
    const seen: string[] = [];
    mockIPC((cmd) => {
      seen.push(cmd);
      if (cmd === "plugin:updater|check") return null;
    });
    await installAndRestart();
    expect(seen).not.toContain("plugin:updater|download_and_install");
    expect(seen).not.toContain("plugin:process|restart");
  });
});
