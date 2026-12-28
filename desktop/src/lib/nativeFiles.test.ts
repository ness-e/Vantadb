// Web-fallback tests for nativeFiles (vitest, jsdom): outside Tauri save
// must trigger an anchor download and open must reject descriptively.
import { describe, expect, it, vi } from "vitest";
import { openTextFile, saveTextFile } from "./nativeFiles";

describe("nativeFiles web fallback", () => {
  it("saveTextFile downloads via blob anchor outside Tauri", async () => {
    expect("__TAURI_INTERNALS__" in window).toBe(false);
    const createURL = vi.fn(() => "blob:fake");
    const revokeURL = vi.fn();
    vi.stubGlobal("URL", { createObjectURL: createURL, revokeObjectURL: revokeURL });
    const click = vi.fn();
    const append = vi.spyOn(document.body, "appendChild");
    const origCreate = document.createElement.bind(document);
    const createSpy = vi.spyOn(document, "createElement").mockImplementation(((tag: string, ...rest: unknown[]) => {
      const el = origCreate(tag as "a");
      if (tag === "a") {
        (el as HTMLAnchorElement).click = click as unknown as () => void;
      }
      return el;
      void rest;
    }) as typeof document.createElement);
    try {
      const res = await saveTextFile("vanta-view.jsonl", "hello");
      expect(res).toEqual({ saved: true });
      expect(createURL).toHaveBeenCalledTimes(1);
      expect(click).toHaveBeenCalledTimes(1);
      expect(revokeURL).toHaveBeenCalledWith("blob:fake");
      expect(append).toHaveBeenCalledTimes(1);
      const anchor = createSpy.mock.results[0]?.value as HTMLAnchorElement;
      expect(anchor.download).toBe("vanta-view.jsonl");
    } finally {
      createSpy.mockRestore();
      append.mockRestore();
      vi.unstubAllGlobals();
    }
  });

  it("openTextFile rejects with a descriptive error outside Tauri", async () => {
    await expect(openTextFile()).rejects.toThrow(/no File System Access/i);
  });
});
