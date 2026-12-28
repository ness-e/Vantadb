// Tauri-path tests for nativeFiles.ts: the wrappers dynamically import the
// dialog/fs plugins, which invoke (read from the installed sources):
//   save dialog -> `plugin:dialog|save` ({ options })
//   open dialog -> `plugin:dialog|open` ({ options })
//   write -> `plugin:fs|write_text_file` (returns void)
//   read  -> `plugin:fs|read_text_file` (returns byte array, TextDecoder-decoded)
import { afterEach, describe, expect, it } from "vitest";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { openTextFile, saveTextFile } from "./nativeFiles";

afterEach(() => {
  clearMocks();
});

describe("nativeFiles Tauri path (mockIPC)", () => {
  it("saveTextFile returns {saved:true, path} when a destination is picked", async () => {
    const written: string[] = [];
    mockIPC((cmd) => {
      if (cmd === "plugin:dialog|save") return "/tmp/x.jsonl";
      if (cmd === "plugin:fs|write_text_file") {
        written.push(cmd);
        return null;
      }
    });
    await expect(saveTextFile("x.jsonl", "hello")).resolves.toEqual({
      saved: true,
      path: "/tmp/x.jsonl",
    });
    expect(written).toEqual(["plugin:fs|write_text_file"]);
  });

  it("saveTextFile returns {saved:false} when the dialog is cancelled", async () => {
    const written: string[] = [];
    mockIPC((cmd) => {
      if (cmd === "plugin:dialog|save") return null;
      if (cmd === "plugin:fs|write_text_file") {
        written.push(cmd);
        return null;
      }
    });
    await expect(saveTextFile("x.jsonl", "hello")).resolves.toEqual({ saved: false });
    expect(written).toEqual([]);
  });

  it("openTextFile reads the picked file as text", async () => {
    mockIPC((cmd) => {
      if (cmd === "plugin:dialog|open") return "/tmp/in.txt";
      if (cmd === "plugin:fs|read_text_file")
        return Array.from(new TextEncoder().encode("file-contents"));
    });
    await expect(openTextFile()).resolves.toEqual({
      cancelled: false,
      contents: "file-contents",
      path: "/tmp/in.txt",
    });
  });

  it("openTextFile returns {cancelled:true} when the dialog is cancelled", async () => {
    mockIPC((cmd) => {
      if (cmd === "plugin:dialog|open") return null;
    });
    await expect(openTextFile()).resolves.toEqual({ cancelled: true });
  });
});
